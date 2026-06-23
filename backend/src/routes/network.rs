use axum::{Json, extract::State, http::StatusCode};
use serde::Serialize;
use std::sync::Arc;

use crate::AppState;

// We define our own response struct rather than returning the raw RPC type.
// Reasons:
//   1. The raw type has 20+ fields — we only need a handful.
//   2. We can flatten data from multiple RPC calls into one clean response.
//   3. Naming and units are ours to control (e.g. uptime_seconds vs uptime).
#[derive(Serialize)]
pub struct NetworkResponse {
    // Node software version as an integer, e.g. 260200 = v26.2.0
    pub version: u64,
    // The "user agent" string the node advertises to peers, e.g. "/Satoshi:26.2.0/"
    pub subversion: String,
    pub connections: usize,
    // Mempool = the waiting room for unconfirmed transactions.
    // Every node keeps its own copy — there is no single shared mempool.
    pub mempool_tx_count: u64,
    pub mempool_size_bytes: u64,
    // The minimum fee rate (BTC/kvB) required for this node to relay a transaction.
    // Transactions below this rate are dropped and never forwarded to peers.
    pub min_relay_fee_btc_kvb: f64,
    // Seconds since the node process started. Useful for showing node stability.
    pub uptime_seconds: u64,
}

// AppError is a simple way to convert any anyhow error into an HTTP 500 response.
// Axum requires handler return types to implement IntoResponse — this wrapper
// lets us use ? inside handlers without writing match blocks everywhere.
pub struct AppError(anyhow::Error);

impl axum::response::IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            // Show the error message in development — strip this in production.
            format!("RPC error: {:#}", self.0),
        )
            .into_response()
    }
}

// Rust's From trait: lets ? automatically convert anyhow::Error into AppError.
impl<E: Into<anyhow::Error>> From<E> for AppError {
    fn from(e: E) -> Self {
        AppError(e.into())
    }
}

// Health check: returns raw blockchain info from the node.
// Useful during development to confirm the Rust backend can reach Bitcoin Core
// before we build the frontend. Hit http://localhost:8000/api/health to verify.
pub async fn health(State(state): State<AppState>) -> Result<Json<serde_json::Value>, AppError> {
    // spawn_blocking runs a synchronous (blocking) function on a dedicated
    // thread pool. bitcoincore-rpc makes blocking HTTP calls — if we ran them
    // directly in an async handler they'd block the Tokio thread and starve
    // other concurrent requests.
    let rpc = Arc::clone(&state.rpc);
    let info = tokio::task::spawn_blocking(move || rpc.blockchain_info()).await??;

    Ok(Json(serde_json::json!({
        "status": "ok",
        "chain": info.chain.to_string(),
        "blocks": info.blocks,
        "headers": info.headers,
        "difficulty": info.difficulty,
        "synced": info.verification_progress > 0.9999,
    })))
}

// Network handler: combines three RPC calls into one response for the dashboard.
pub async fn handler(State(state): State<AppState>) -> Result<Json<NetworkResponse>, AppError> {
    let rpc = Arc::clone(&state.rpc);

    // Run all three RPC calls concurrently on the blocking thread pool.
    // tokio::join! waits for all futures to complete. This cuts latency:
    // three sequential 50ms calls = 150ms; three concurrent = ~50ms.
    let rpc2 = Arc::clone(&rpc);
    let rpc3 = Arc::clone(&rpc);
    let rpc4 = Arc::clone(&rpc);

    let (net, mempool, uptime) = tokio::join!(
        tokio::task::spawn_blocking(move || rpc2.network_info()),
        tokio::task::spawn_blocking(move || rpc3.mempool_info()),
        tokio::task::spawn_blocking(move || rpc4.uptime()),
    );

    let net = net??;
    let mempool = mempool??;
    let uptime = uptime??;

    Ok(Json(NetworkResponse {
        version: net.version as u64,
        subversion: net.subversion,
        connections: net.connections,
        // mempool.size and .bytes come back as usize from the RPC crate.
        // as u64 is safe here — mempool counts will never overflow u64.
        mempool_tx_count: mempool.size as u64,
        mempool_size_bytes: mempool.bytes as u64,
        // relay_fee is an Amount type (satoshis). to_btc() converts to f64 BTC.
        min_relay_fee_btc_kvb: net.relay_fee.to_btc(),
        uptime_seconds: uptime,
    }))
}
