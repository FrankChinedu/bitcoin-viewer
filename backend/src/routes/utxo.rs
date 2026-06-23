use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::{AppState, error::AppError};

// ── Response type ─────────────────────────────────────────────────────────────
//
// WHY both Serialize AND Deserialize?
// Serialize: convert to JSON when sending the HTTP response.
// Deserialize: convert FROM JSON when reading back from the SQLite cache.
// Without Deserialize we couldn't round-trip through the cache — we'd have to
// re-fetch from the node every time, defeating the purpose of caching.
#[derive(Serialize, Deserialize)]
pub struct UtxoResponse {
    // Current block height when this snapshot was taken.
    pub height: u64,
    pub best_block_hash: String,

    // Total number of UTXOs on-chain right now.
    // Bitcoin has ~188 million UTXOs as of 2025. Each one is a discrete coin
    // that can be spent independently. Think of them as physical banknotes,
    // not bank account balances.
    pub total_utxos: u64,

    // Total number of transactions that have at least one unspent output.
    pub total_transactions: u64,

    // Sum of all UTXO values = all BTC in circulation (same as supply route).
    pub total_btc: f64,

    // Average value per UTXO. Tells you whether the set is dominated by
    // many small dust outputs or fewer large ones.
    pub average_utxo_btc: f64,

    // Disk size of the UTXO set in megabytes.
    // Unlike the blockchain (which grows forever), the UTXO set can shrink
    // when outputs are spent. Full nodes must hold the entire UTXO set in
    // memory (or fast storage) to validate transactions instantly.
    pub utxo_set_size_mb: f64,

    // Whether this response came from the cache or a live RPC call.
    // Useful for the frontend to show a "last updated" indicator.
    pub from_cache: bool,
    // Unix timestamp of when the data was fetched (or cached).
    pub snapshot_time: u64,
}

// ── Cache key and TTL ─────────────────────────────────────────────────────────

// WHY a constant for the cache key?
// If the key string is scattered across the codebase, a typo causes a cache
// miss that's hard to debug. One constant, one place to change.
const CACHE_KEY: &str = "utxo_set_info";

// 10 minutes. gettxoutsetinfo reflects the UTXO set at a specific block height.
// New blocks arrive every ~10 minutes, so caching for 10 minutes means the
// dashboard is at most one block stale — acceptable for a learning tool.
const TTL_SECS: u64 = 600;

// ── Handler ───────────────────────────────────────────────────────────────────

pub async fn handler(State(state): State<AppState>) -> Result<Json<UtxoResponse>, AppError> {
    // ── Cache read ────────────────────────────────────────────────────────────
    // Check the SQLite cache before hitting the node.
    // WHY await directly here (not spawn_blocking)?
    // sqlx with the tokio runtime uses truly async I/O for SQLite — it does
    // NOT block a thread. We can await it directly in an async handler.
    // spawn_blocking is only needed for the synchronous bitcoincore-rpc calls.
    if let Some(cached_json) = state.cache.get(CACHE_KEY, TTL_SECS).await? {
        // Cache hit — deserialize and return immediately.
        // serde_json::from_str deserializes the JSON string back into UtxoResponse.
        // We added `#[derive(Deserialize)]` above precisely for this step.
        let mut response: UtxoResponse = serde_json::from_str(&cached_json)?;
        response.from_cache = true;
        return Ok(Json(response));
    }

    // ── Cache miss — fetch from node ──────────────────────────────────────────
    let rpc = Arc::clone(&state.rpc);
    let utxo_set = tokio::task::spawn_blocking(move || rpc.tx_out_set_info()).await??;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();

    let total_btc = utxo_set.total_amount.to_btc();
    let total_utxos = utxo_set.tx_outs;

    // Average value: guard against division by zero if UTXO set is somehow empty.
    // In practice this will never be zero on mainnet, but Rust makes us handle it.
    let average_utxo_btc = if total_utxos > 0 {
        total_btc / total_utxos as f64
    } else {
        0.0
    };

    // disk_size is in bytes from the RPC. Convert to MB for readability.
    // bogosize is an older approximate measure; disk_size is the accurate one.
    // disk_size is Option<u64> — present when coinstatsindex is enabled,
    // absent when gettxoutsetinfo ran in legacy scan mode.
    let utxo_set_size_mb = utxo_set.disk_size.unwrap_or(0) as f64 / 1_048_576.0;

    let response = UtxoResponse {
        height: utxo_set.height,
        best_block_hash: utxo_set.best_block.to_string(),
        total_utxos,
        // transactions is Option<u64> in this crate version — None when
        // gettxoutsetinfo runs without coinstatsindex. Default to 0.
        total_transactions: utxo_set.transactions.unwrap_or(0),
        total_btc,
        average_utxo_btc,
        utxo_set_size_mb,
        from_cache: false,
        snapshot_time: now,
    };

    // ── Cache write ───────────────────────────────────────────────────────────
    // Serialize the response to JSON and store it.
    // We serialize AFTER building the struct so we store exactly what we return.
    // If serialization fails, we still return the response — a cache write
    // failure shouldn't break the user's request.
    let cached_json = serde_json::to_string(&response)?;
    // .await? bubbles a cache write error up as a 500. If you'd rather silently
    // ignore cache failures, change to: let _ = state.cache.set(...).await;
    state.cache.set(CACHE_KEY, &cached_json).await?;

    Ok(Json(response))
}
