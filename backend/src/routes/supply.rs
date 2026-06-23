use axum::{Json, extract::State};
use serde::Serialize;
use std::sync::Arc;

use crate::{AppState, error::AppError};

// ── Response types ────────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct SupplyResponse {
    // The hard cap. This value is enforced by every node independently —
    // no company or government can change it without convincing every node
    // operator in the world to upgrade to a new version that changes this rule.
    pub total_cap_btc: f64,
    // Actual BTC in circulation right now, from gettxoutsetinfo.
    // This is the sum of every UTXO on the chain — real, verified supply.
    pub mined_btc: f64,
    // 21,000,000 - mined_btc. Will take until ~year 2140 to reach zero.
    pub remaining_btc: f64,
    // Percentage of the total supply that has been mined so far.
    pub percent_mined: f64,
    // Total number of individual UTXOs that currently exist on-chain.
    // Each UTXO is a discrete coin. Your wallet "balance" is the sum of
    // UTXOs your keys can sign. There is no account with a running total.
    pub utxo_count: u64,
    pub current_height: u64,
    // The complete issuance schedule from genesis to last ever subsidy.
    // This is pure math — fully deterministic from the protocol rules.
    pub subsidy_schedule: Vec<EraInfo>,
}

#[derive(Serialize)]
pub struct EraInfo {
    // Which halving era. Era 0 = genesis (50 BTC), era 4 = current (3.125 BTC).
    pub era: u64,
    pub start_block: u64,
    // Last block of this era (inclusive). The halving happens at start of next era.
    pub end_block: u64,
    // Block reward in BTC for this era.
    pub subsidy_btc: f64,
    // Same value in satoshis (1 BTC = 100,000,000 satoshis).
    // WHY store both? Satoshis are the actual unit Bitcoin uses internally.
    // BTC is just a human-readable presentation. Every node does math in satoshis.
    pub subsidy_satoshis: u64,
    // Total new BTC created in this entire era: subsidy × 210,000 blocks.
    pub total_era_btc: f64,
    // Highlights the current era in the UI.
    pub is_current: bool,
}

// ── Subsidy schedule ──────────────────────────────────────────────────────────

// WHY a pure function with no RPC calls?
// The entire Bitcoin issuance schedule is deterministic from two constants:
// the initial subsidy (50 BTC) and the halving interval (210,000 blocks).
// No network call needed — we can compute all 33 eras in microseconds.
//
// This is one of Bitcoin's key properties: the supply schedule is known in
// advance by every participant. There is no central bank to change it.
fn build_subsidy_schedule(current_height: u64) -> Vec<EraInfo> {
    const HALVING_INTERVAL: u64 = 210_000;
    // WHY work in satoshis, not BTC?
    // Floating-point arithmetic accumulates rounding errors. Bitcoin's consensus
    // rules are defined in integer satoshis. Using f64 for the actual schedule
    // math would introduce drift that doesn't match what nodes actually compute.
    // We convert to f64 BTC only at the very end, for display.
    const INITIAL_SUBSIDY_SATS: u64 = 50 * 100_000_000; // 5,000,000,000 satoshis

    let current_era = current_height / HALVING_INTERVAL;
    let mut schedule = Vec::new();
    let mut era = 0u64;

    loop {
        // WHY bit shift (>>) instead of dividing by 2^era?
        // `>> era` is exactly "divide by 2, era times" — no floating point,
        // no rounding, matches what Bitcoin Core actually computes.
        // When era >= 64, >> would overflow u64, but subsidy hits 0 long before
        // that (era 33 is the last non-zero era, at ~year 2137).
        let subsidy_sats = INITIAL_SUBSIDY_SATS >> era;

        // Subsidy eventually shifts to 0 — that's our termination condition.
        // After this point, miners earn only transaction fees. Whether fees
        // alone can sustain mining security is an open research question.
        if subsidy_sats == 0 {
            break;
        }

        let start_block = era * HALVING_INTERVAL;
        // end_block is inclusive: era 0 runs blocks 0–209,999
        let end_block = start_block + HALVING_INTERVAL - 1;

        schedule.push(EraInfo {
            era,
            start_block,
            end_block,
            subsidy_satoshis: subsidy_sats,
            subsidy_btc: subsidy_sats as f64 / 100_000_000.0,
            // Total coins issued this era. This geometric series converges to
            // 21,000,000 BTC: 10.5M + 5.25M + 2.625M + … → 21M.
            total_era_btc: (subsidy_sats * HALVING_INTERVAL) as f64 / 100_000_000.0,
            is_current: era == current_era,
        });

        era += 1;
    }

    schedule
}

// ── Handler ───────────────────────────────────────────────────────────────────

pub async fn handler(State(state): State<AppState>) -> Result<Json<SupplyResponse>, AppError> {
    // Run gettxoutsetinfo and getblockcount concurrently.
    // WHY concurrent here? gettxoutsetinfo is the slow one (even with
    // coinstatsindex it does some work). block_count is instant. No reason
    // to wait for one before starting the other.
    let rpc_a = Arc::clone(&state.rpc);
    let rpc_b = Arc::clone(&state.rpc);

    let (utxo_set, height) = tokio::join!(
        tokio::task::spawn_blocking(move || rpc_a.tx_out_set_info()),
        tokio::task::spawn_blocking(move || rpc_b.block_count()),
    );

    let utxo_set = utxo_set??;
    let height = height??;

    // NOTE: if the coinstatsindex reindex is still running, tx_out_set_info()
    // falls back to scanning mode which can take ~20 minutes. Once the reindex
    // finishes (check with `bitcoin-cli getindexinfo`), this call will be instant.

    const TOTAL_CAP_BTC: f64 = 21_000_000.0;

    // total_amount is a Bitcoin Amount type (wraps u64 satoshis).
    // .to_btc() converts to f64 for the JSON response.
    let mined_btc = utxo_set.total_amount.to_btc();
    let remaining_btc = TOTAL_CAP_BTC - mined_btc;

    // WHY f64 for percentage? We're only displaying this, not doing consensus
    // math. f64 precision (15 significant digits) is more than enough here.
    let percent_mined = (mined_btc / TOTAL_CAP_BTC) * 100.0;

    Ok(Json(SupplyResponse {
        total_cap_btc: TOTAL_CAP_BTC,
        mined_btc,
        remaining_btc,
        percent_mined,
        // txouts = total number of UTXOs in the set right now.
        utxo_count: utxo_set.tx_outs,
        current_height: height,
        subsidy_schedule: build_subsidy_schedule(height),
    }))
}
