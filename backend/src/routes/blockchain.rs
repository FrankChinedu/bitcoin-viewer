use axum::{Json, extract::State};
use serde::Serialize;
use std::sync::Arc;

use crate::{AppState, error::AppError};

// ── Response types ────────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct BlockchainResponse {
    pub height: u64,
    pub best_block_hash: String,
    // "main", "test", or "regtest" — which Bitcoin network the node is on.
    pub chain: String,
    // Difficulty is a floating-point measure of how hard the proof-of-work
    // puzzle is. It's relative to the genesis block (difficulty 1.0).
    // At block ~955k, difficulty is ~125 trillion — miners must try 125 trillion
    // hashes on average to find a valid block.
    pub difficulty: f64,
    pub halving: HalvingInfo,
    // The five most recent blocks, newest first.
    pub recent_blocks: Vec<BlockSummary>,
}

#[derive(Serialize)]
pub struct HalvingInfo {
    // Which halving era we're in. 0 = genesis (50 BTC reward), 4 = current.
    // The 4th halving occurred at block 840,000 in April 2024.
    pub halving_number: u64,
    // Block height at which the NEXT halving will occur.
    pub next_halving_height: u64,
    // How many blocks remain until that height.
    pub blocks_until_next: u64,
    // Rough estimate: assumes exactly 10 minutes per block.
    // Real time varies because difficulty adjusts, not block timing.
    pub estimated_days: f64,
    // Current block subsidy in BTC. Starts at 50, halves every 210,000 blocks.
    // This is newly created Bitcoin — the ONLY way new coins enter circulation.
    pub current_subsidy_btc: f64,
    // What the subsidy becomes after the next halving.
    pub next_subsidy_btc: f64,
}

#[derive(Serialize)]
pub struct BlockSummary {
    pub height: u64,
    pub hash: String,
    // Unix timestamp of when the miner claimed to produce this block.
    // Miners can fudge this slightly (within limits the protocol enforces),
    // so it is not a precise clock — it's a rough ordering signal.
    pub time: u64,
    pub tx_count: usize,
    // Size in bytes of the serialized block (legacy, pre-SegWit measure).
    pub size: usize,
    // Weight in weight units — the SegWit-aware measure. Max 4,000,000 wu.
    // SegWit (activated 2017) changed how block capacity is measured:
    // witness data (signatures) counts as 1 wu/byte, other data as 4 wu/byte.
    // This lets more transactions fit in a block without changing the hard limit.
    pub weight: usize,
}

// ── Halving math ──────────────────────────────────────────────────────────────

// WHY pure function?
// This calculation is pure math — no I/O, no side effects, no async.
// Keeping it as a standalone fn makes it trivial to test and read in isolation.
fn compute_halving(height: u64) -> HalvingInfo {
    // Bitcoin hard-codes 210,000 blocks between halvings.
    // This is not configurable — changing it would be a hard fork requiring
    // consensus from every node on the network.
    const HALVING_INTERVAL: u64 = 210_000;
    const INITIAL_SUBSIDY_BTC: f64 = 50.0;

    // Integer division gives us which era we're in.
    // e.g. height 955,028 / 210,000 = 4  (4 halvings have occurred)
    let halving_number = height / HALVING_INTERVAL;

    let next_halving_height = (halving_number + 1) * HALVING_INTERVAL;
    let blocks_remaining = next_halving_height - height;

    // 10 minutes per block × blocks_remaining → minutes → days
    let estimated_days = (blocks_remaining as f64 * 10.0) / (60.0 * 24.0);

    // Each halving divides the subsidy by 2. Using pow(2, n) avoids
    // floating-point drift from repeated division.
    // WHY f64 for BTC amounts? Bitcoin's smallest unit is 1 satoshi = 0.00000001 BTC.
    // The subsidy will eventually be 0 satoshis (after 33 halvings ~year 2140).
    // f64 has enough precision for the values we'll ever see here.
    let current_subsidy_btc = INITIAL_SUBSIDY_BTC / (1u64 << halving_number) as f64;
    let next_subsidy_btc = current_subsidy_btc / 2.0;

    HalvingInfo {
        halving_number,
        next_halving_height,
        blocks_until_next: blocks_remaining,
        estimated_days,
        current_subsidy_btc,
        next_subsidy_btc,
    }
}

// ── Handler ───────────────────────────────────────────────────────────────────

pub async fn handler(State(state): State<AppState>) -> Result<Json<BlockchainResponse>, AppError> {
    // Fetch chain info first — we need the current height before we can
    // request individual block hashes.
    let rpc = Arc::clone(&state.rpc);
    let info = tokio::task::spawn_blocking(move || rpc.blockchain_info()).await??;

    let height = info.blocks;

    // Spawn 5 concurrent block fetches for the most recent blocks.
    // WHY a loop instead of explicit rpc2/rpc3/rpc4 clones?
    // Five explicit clones would work but is repetitive. A loop scales cleanly
    // if we ever want to change the count. All handles are created before any
    // .await, so all 5 fetches run concurrently on the blocking thread pool.
    let handles: Vec<_> = (0..5u64)
        .map(|i| {
            let rpc = Arc::clone(&state.rpc);
            // Move `i` and `height` into the closure — closures in spawn_blocking
            // must own all captured values because they run on a different thread.
            tokio::task::spawn_blocking(move || {
                let target = height.saturating_sub(i);
                // Two sequential RPC calls inside one spawn_blocking task:
                // hash lookup then block fetch. Keeping them together avoids
                // spawning 10 tasks (one hash + one block per height).
                rpc.block_hash(target)
                    .and_then(|hash| rpc.block(&hash))
            })
        })
        .collect();

    // Await all handles in order. Because we collected before awaiting,
    // all 5 tasks are already running in parallel — we're just gathering results.
    let mut recent_blocks = Vec::with_capacity(5);
    for handle in handles {
        // Double ?? again: JoinError (task panicked) then our anyhow::Result.
        // If any single block fetch fails we bubble the error up.
        let block = handle.await??;
        recent_blocks.push(BlockSummary {
            height: block.height as u64,
            hash: block.hash.to_string(),
            time: block.time as u64,
            // block.tx is a Vec<Txid> — its length is the transaction count.
            tx_count: block.tx.len(),
            size: block.size,
            weight: block.weight,
        });
    }

    Ok(Json(BlockchainResponse {
        height,
        best_block_hash: info.best_block_hash.to_string(),
        // "main" on mainnet. Distinguishes mainnet / testnet / regtest at a glance.
        chain: info.chain.to_string(),
        difficulty: info.difficulty,
        halving: compute_halving(height),
        recent_blocks,
    }))
}
