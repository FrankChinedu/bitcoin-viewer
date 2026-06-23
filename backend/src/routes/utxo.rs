use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::{AppState, error::AppError};

// ── Response type ─────────────────────────────────────────────────────────────
//
// WHY both Serialize AND Deserialize?
// Serialize: convert to JSON when sending the HTTP response.
// Deserialize: convert FROM JSON when reading back from the SQLite cache.
// Without Deserialize we couldn't round-trip through the cache.
#[derive(Serialize, Deserialize)]
pub struct UtxoResponse {
    // Current block height when this snapshot was taken.
    pub height: u64,
    pub best_block: String,

    // Total number of UTXOs on-chain right now.
    // Bitcoin has ~190 million UTXOs. Each one is a discrete coin that can be
    // spent independently. Your wallet "balance" is the sum of UTXOs your keys
    // can sign. There is no account with a running total.
    pub total_utxos: u64,

    // Sum of all UTXO values = all BTC in circulation.
    pub total_btc: f64,

    // Disk size of the UTXO set in megabytes.
    // Unlike the blockchain (which grows forever), the UTXO set can shrink
    // when outputs are spent. Full nodes must hold the entire UTXO set in
    // fast storage to validate transactions instantly.
    pub utxo_set_size_mb: f64,

    // Total transactions that have at least one unspent output.
    pub transactions: u64,

    // Whether this response came from the cache or a live RPC call.
    pub from_cache: bool,
    // Unix timestamp of when the data was fetched or cached.
    pub snapshot_time: u64,

    // True when coinstatsindex is still building. The numeric fields above
    // will be 0 — the index must finish before they're available.
    // Check progress: `bitcoin-cli getindexinfo`
    pub index_syncing: bool,
}

// ── Cache key and TTL ─────────────────────────────────────────────────────────

const CACHE_KEY: &str = "utxo_set_info";

// 10 minutes. New blocks arrive every ~10 minutes, so this is at most one
// block stale — acceptable for a learning dashboard.
const TTL_SECS: u64 = 600;

// ── Handler ───────────────────────────────────────────────────────────────────

pub async fn handler(State(state): State<AppState>) -> Result<Json<UtxoResponse>, AppError> {
    // ── Cache read ────────────────────────────────────────────────────────────
    if let Some(cached_json) = state.cache.get(CACHE_KEY, TTL_SECS).await? {
        let mut response: UtxoResponse = serde_json::from_str(&cached_json)?;
        response.from_cache = true;
        return Ok(Json(response));
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();

    // ── Try gettxoutsetinfo ───────────────────────────────────────────────────
    let rpc_a = Arc::clone(&state.rpc);
    let rpc_b = Arc::clone(&state.rpc);

    // Fetch height alongside gettxoutsetinfo — height is always available
    // even when the coinstatsindex is still building.
    let (utxo_result, height_result) = tokio::join!(
        tokio::task::spawn_blocking(move || rpc_a.tx_out_set_info()),
        tokio::task::spawn_blocking(move || rpc_b.block_count()),
    );

    // If the coinstatsindex is still syncing, gettxoutsetinfo returns an error.
    // Return a partial response so the page loads with a "syncing" indicator
    // instead of a 500 error.
    let (response, should_cache) = match utxo_result? {
        Err(_) => {
            let height = height_result??;
            // Fetch the best block hash from blockchain_info for display.
            let rpc_c = Arc::clone(&state.rpc);
            let chain_info =
                tokio::task::spawn_blocking(move || rpc_c.blockchain_info()).await??;

            let r = UtxoResponse {
                height,
                best_block: chain_info.best_block_hash.to_string(),
                total_utxos: 0,
                total_btc: 0.0,
                utxo_set_size_mb: 0.0,
                transactions: 0,
                from_cache: false,
                snapshot_time: now,
                index_syncing: true,
            };
            (r, false) // don't cache the syncing placeholder
        }
        Ok(utxo_set) => {
            let total_btc = utxo_set.total_amount.to_btc();
            let total_utxos = utxo_set.tx_outs;

            let r = UtxoResponse {
                height: utxo_set.height,
                best_block: utxo_set.best_block.to_string(),
                total_utxos,
                total_btc,
                // disk_size is Option<u64> — present with coinstatsindex, absent without.
                utxo_set_size_mb: utxo_set.disk_size.unwrap_or(0) as f64 / 1_048_576.0,
                // transactions is Option<u64> — None without coinstatsindex.
                transactions: utxo_set.transactions.unwrap_or(0),
                from_cache: false,
                snapshot_time: now,
                index_syncing: false,
            };
            (r, true)
        }
    };

    if should_cache {
        let cached_json = serde_json::to_string(&response)?;
        state.cache.set(CACHE_KEY, &cached_json).await?;
    }

    Ok(Json(response))
}
