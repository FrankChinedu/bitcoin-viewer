// ── Why these imports? ────────────────────────────────────────────────────────
// axum::Json         — wraps any Serialize type into an HTTP JSON response body
// axum::extract::State — pulls shared AppState out of the request context
// axum::http::StatusCode — typed HTTP status codes (500, 200, etc.)
// serde::Serialize   — derive macro that lets our struct be converted to JSON
// std::sync::Arc     — thread-safe shared pointer (see AppState comment below)
use axum::{Json, extract::State, http::StatusCode};
use serde::Serialize;
use std::sync::Arc;

use crate::AppState;

// ── Why a custom response struct? ────────────────────────────────────────────
// The raw `bitcoincore_rpc::json::GetNetworkInfoResult` type has 20+ fields.
// We define our own struct for three reasons:
//   1. Send only what the frontend needs — smaller payload, clearer contract.
//   2. Flatten across multiple RPC calls. This single response merges data from
//      getnetworkinfo + getmempoolinfo + uptime — three separate RPC calls.
//   3. We control naming and units. The RPC type calls it `relay_fee` (an Amount
//      type in satoshis); we expose it as `min_relay_fee_btc_kvb` (f64 BTC/kvB)
//      so the frontend doesn't need to know about internal Bitcoin types.
#[derive(Serialize)]
pub struct NetworkResponse {
    // Version integer, e.g. 260200 means Bitcoin Core v26.2.0.
    // Encoded as major * 10000 + minor * 100 + patch.
    pub version: u64,

    // The "user agent" string this node broadcasts to peers on the P2P network.
    // Example: "/Satoshi:26.2.0/" — "Satoshi" is the historical name of the
    // reference client. Other implementations use different strings.
    pub subversion: String,

    // Number of open peer connections. Bitcoin Core defaults to max 125.
    // More peers = more redundancy but also more bandwidth.
    pub connections: usize,

    // How many transactions are waiting in this node's mempool.
    // KEY BITCOIN CONCEPT: there is no global shared mempool. Every node
    // independently decides which transactions to keep based on its own
    // min-fee policy. Two nodes can have completely different mempools.
    pub mempool_tx_count: u64,

    // Total bytes consumed by mempool transactions. Default max is 300 MB.
    // When the mempool fills up, the node evicts the lowest-fee transactions.
    pub mempool_size_bytes: u64,

    // Minimum fee rate (BTC per 1000 virtual bytes) for this node to accept
    // and relay a transaction. Below this rate, the node drops the transaction
    // and doesn't forward it to peers — it will never reach miners.
    pub min_relay_fee_btc_kvb: f64,

    // Seconds since the node process started. Shows node stability over time.
    pub uptime_seconds: u64,
}

// ── Why AppError? ─────────────────────────────────────────────────────────────
// Axum requires every handler to return a type that implements `IntoResponse`.
// Our RPC calls return `anyhow::Result<T>` which doesn't implement that trait.
// AppError is a thin wrapper that:
//   - Holds any anyhow error
//   - Converts it to an HTTP 500 response with the error message in the body
//   - Implements From<E> so the ? operator auto-converts errors in handlers
//
// Without this pattern you'd have to write .map_err(...) on every RPC call.
pub struct AppError(anyhow::Error);

impl axum::response::IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            // {:#} = "alternate" debug format in anyhow — prints the full
            // error chain including all .context() messages we attached in rpc.rs.
            // e.g. "Cannot connect to Bitcoin Core RPC: connection refused"
            // Strip or log-only this in production to avoid leaking internals.
            format!("RPC error: {:#}", self.0),
        )
            .into_response()
    }
}

// Why impl<E: Into<anyhow::Error>>?
// This generic impl means ANY error type that can become an anyhow::Error
// automatically becomes an AppError. So `?` works on both anyhow errors
// AND on JoinError (from spawn_blocking) inside the same handler.
impl<E: Into<anyhow::Error>> From<E> for AppError {
    fn from(e: E) -> Self {
        AppError(e.into())
    }
}

// ── Health check ──────────────────────────────────────────────────────────────
// Calls getblockchaininfo and returns a minimal status object.
// Purpose: confirm during development that the Rust server can reach the node
// before we build any frontend. Run `curl http://localhost:8000/api/health`.
pub async fn health(State(state): State<AppState>) -> Result<Json<serde_json::Value>, AppError> {
    // ── Why spawn_blocking? ───────────────────────────────────────────────────
    // Tokio is an async runtime — it runs many tasks on a small thread pool.
    // If one task blocks a thread (e.g. making a synchronous HTTP call), all
    // other tasks waiting on that thread are frozen.
    //
    // bitcoincore-rpc uses synchronous (blocking) HTTP under the hood.
    // spawn_blocking moves the call to a *separate* thread pool reserved for
    // blocking work, so Tokio's async threads stay free.
    //
    // The `move` keyword transfers ownership of `rpc` into the closure.
    // We can't borrow it across threads — Rust enforces this at compile time.
    let rpc = Arc::clone(&state.rpc);
    let info = tokio::task::spawn_blocking(move || rpc.blockchain_info()).await??;
    // Note the double `??`:
    //   First `?`  — unwraps the JoinError from spawn_blocking (task panicked?)
    //   Second `?` — unwraps our anyhow::Result from blockchain_info()

    Ok(Json(serde_json::json!({
        "status": "ok",
        "chain": info.chain.to_string(),
        "blocks": info.blocks,
        "headers": info.headers,
        "difficulty": info.difficulty,
        // verification_progress is a float 0.0–1.0. > 0.9999 means fully synced.
        "synced": info.verification_progress > 0.9999,
    })))
}

// ── Network handler ───────────────────────────────────────────────────────────
// Combines getnetworkinfo + getmempoolinfo + uptime into one dashboard payload.
pub async fn handler(State(state): State<AppState>) -> Result<Json<NetworkResponse>, AppError> {
    // Arc::clone doesn't copy the data — it increments a reference count.
    // We need three clones because each spawn_blocking closure takes ownership
    // of its own Arc handle. When each closure finishes, its Arc is dropped
    // and the count decrements. The underlying BitcoinRpc is only freed when
    // ALL Arc handles are dropped (i.e. when the server shuts down).
    let rpc = Arc::clone(&state.rpc);
    let rpc2 = Arc::clone(&rpc);
    let rpc3 = Arc::clone(&rpc);
    let rpc4 = Arc::clone(&rpc);

    // ── Why tokio::join!? ─────────────────────────────────────────────────────
    // Each RPC call takes ~50ms (a round-trip to the node over localhost).
    // Sequential: 50 + 50 + 50 = 150ms per request.
    // Concurrent: all three fire at once → ~50ms per request.
    //
    // tokio::join! starts all three futures simultaneously and waits until
    // ALL of them complete. It does NOT cancel if one fails — we check errors
    // individually after. If you wanted "fail fast on first error" you'd use
    // tokio::try_join! instead.
    let (net, mempool, uptime) = tokio::join!(
        tokio::task::spawn_blocking(move || rpc2.network_info()),
        tokio::task::spawn_blocking(move || rpc3.mempool_info()),
        tokio::task::spawn_blocking(move || rpc4.uptime()),
    );

    // Unwrap both layers of Result from each join handle (see double ?? above).
    let net = net??;
    let mempool = mempool??;
    let uptime = uptime??;

    Ok(Json(NetworkResponse {
        // net.version is i64 in the RPC crate. Bitcoin Core versions are always
        // positive so casting to u64 is safe.
        version: net.version as u64,
        subversion: net.subversion,
        connections: net.connections,
        // mempool.size and .bytes are usize (pointer-width integer on this machine).
        // u64 is a safer cross-platform type for JSON — usize varies by OS arch.
        mempool_tx_count: mempool.size as u64,
        mempool_size_bytes: mempool.bytes as u64,
        // net.relay_fee is bitcoincore_rpc::bitcoin::Amount (wraps u64 satoshis).
        // .to_btc() converts to f64 BTC. We use f64 here because fee rates are
        // small decimals (e.g. 0.00001 BTC/kvB) and JSON has no Decimal type.
        min_relay_fee_btc_kvb: net.relay_fee.to_btc(),
        uptime_seconds: uptime,
    }))
}
