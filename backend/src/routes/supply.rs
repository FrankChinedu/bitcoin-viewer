use axum::{Json, extract::State};
use serde::Serialize;
use std::sync::Arc;

use crate::{AppState, error::AppError};

// ── Response types ────────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct SupplyResponse {
    pub height: u64,
    // Total BTC issued so far. From gettxoutsetinfo when the coinstatsindex is
    // ready; computed from the subsidy schedule math otherwise (see below).
    pub total_issued_btc: f64,
    // The hard cap — 20,999,999.9769 BTC when all fractions are summed precisely.
    // Commonly rounded to 21,000,000. Enforced by every node independently.
    pub max_supply_btc: f64,
    pub percent_issued: f64,
    // Which halving period we're in. Era 0 = genesis (50 BTC/block),
    // era 4 = current (3.125 BTC/block as of the April 2024 halving).
    pub current_era: u64,
    pub current_subsidy_btc: f64,
    pub eras: Vec<EraInfo>,
    // True when gettxoutsetinfo wasn't available (coinstatsindex still syncing)
    // and total_issued_btc was computed from the schedule instead.
    pub is_estimated: bool,
}

#[derive(Serialize)]
pub struct EraInfo {
    pub era: u64,
    pub subsidy_btc: f64,
    pub start_height: u64,
    // Inclusive last block of the era. Every era ends at a concrete height.
    pub end_height: u64,
    // Total new BTC minted in this era: subsidy × 210,000 blocks.
    pub total_btc: f64,
    // True if this era's final block has already been mined.
    pub already_mined: bool,
}

// ── Subsidy schedule ──────────────────────────────────────────────────────────

// WHY a pure function with no RPC calls?
// The entire Bitcoin issuance schedule is deterministic from two constants:
// the initial subsidy (50 BTC) and the halving interval (210,000 blocks).
// No network call needed — we can compute all 33 eras in microseconds.
fn build_subsidy_schedule(current_height: u64) -> Vec<EraInfo> {
    const HALVING_INTERVAL: u64 = 210_000;
    // WHY work in satoshis, not BTC?
    // Floating-point arithmetic accumulates rounding errors. Bitcoin's consensus
    // rules are defined in integer satoshis. Using f64 for the actual schedule
    // math would introduce drift that doesn't match what nodes actually compute.
    const INITIAL_SUBSIDY_SATS: u64 = 50 * 100_000_000;

    let current_era = current_height / HALVING_INTERVAL;
    let mut schedule = Vec::new();
    let mut era = 0u64;

    loop {
        // WHY bit shift (>>) instead of dividing by 2^era?
        // `>> era` is exactly "divide by 2, era times" — no floating point,
        // no rounding, matches what Bitcoin Core actually computes.
        let subsidy_sats = INITIAL_SUBSIDY_SATS >> era;

        // Subsidy eventually shifts to 0 — that's our termination condition.
        // After this point, miners earn only transaction fees. Whether fees
        // alone can sustain mining security is an open research question.
        if subsidy_sats == 0 {
            break;
        }

        let start_height = era * HALVING_INTERVAL;
        let end_height = start_height + HALVING_INTERVAL - 1;

        schedule.push(EraInfo {
            era,
            subsidy_btc: subsidy_sats as f64 / 100_000_000.0,
            start_height,
            end_height,
            // Total coins issued this era. This geometric series converges to
            // 21,000,000 BTC: 10.5M + 5.25M + 2.625M + … → 21M.
            total_btc: (subsidy_sats * HALVING_INTERVAL) as f64 / 100_000_000.0,
            already_mined: era < current_era,
        });

        era += 1;
    }

    schedule
}

// Compute the total BTC that should have been mined up to and including `height`.
// Used as a fallback when gettxoutsetinfo is unavailable (coinstatsindex syncing).
//
// This gives the theoretical issuance, not the actual UTXO set sum. They differ
// by a tiny amount due to unspendable outputs (genesis coinbase, OP_RETURN, etc.)
// but the difference is less than 50 BTC — negligible for display.
fn compute_issued_from_height(height: u64) -> f64 {
    const HALVING_INTERVAL: u64 = 210_000;
    const INITIAL_SUBSIDY_SATS: u64 = 50 * 100_000_000;

    let mut total_sats = 0u64;
    let mut era = 0u64;

    loop {
        let subsidy_sats = INITIAL_SUBSIDY_SATS >> era;
        if subsidy_sats == 0 {
            break;
        }

        let era_start = era * HALVING_INTERVAL;
        let era_end = era_start + HALVING_INTERVAL; // exclusive upper bound

        if height + 1 >= era_end {
            // This era is fully mined — add all 210,000 blocks.
            total_sats = total_sats.saturating_add(subsidy_sats * HALVING_INTERVAL);
        } else {
            // Current era — only some blocks mined: blocks era_start..=height.
            let blocks_in_era = height - era_start + 1;
            total_sats = total_sats.saturating_add(subsidy_sats * blocks_in_era);
            break;
        }

        era += 1;
    }

    total_sats as f64 / 100_000_000.0
}

// ── Handler ───────────────────────────────────────────────────────────────────

pub async fn handler(State(state): State<AppState>) -> Result<Json<SupplyResponse>, AppError> {
    let rpc_a = Arc::clone(&state.rpc);
    let rpc_b = Arc::clone(&state.rpc);

    // Fetch block height concurrently with gettxoutsetinfo.
    // Even if gettxoutsetinfo fails we still need the height for the schedule.
    let (utxo_result, height_result) = tokio::join!(
        tokio::task::spawn_blocking(move || rpc_a.tx_out_set_info()),
        tokio::task::spawn_blocking(move || rpc_b.block_count()),
    );

    let height = height_result??;

    // Graceful degradation: if the coinstatsindex is still building,
    // gettxoutsetinfo returns an RPC error. Fall back to computing the
    // theoretical issued supply from the subsidy schedule math.
    // The math is exact modulo unspendable outputs (< 50 BTC off on mainnet).
    let (total_issued_btc, is_estimated) = match utxo_result? {
        Ok(utxo_set) => (utxo_set.total_amount.to_btc(), false),
        Err(_) => (compute_issued_from_height(height), true),
    };

    const MAX_SUPPLY_BTC: f64 = 21_000_000.0;
    const HALVING_INTERVAL: u64 = 210_000;
    const INITIAL_SUBSIDY_SATS: u64 = 50 * 100_000_000;

    let current_era = height / HALVING_INTERVAL;
    let current_subsidy_sats = INITIAL_SUBSIDY_SATS >> current_era;
    let current_subsidy_btc = current_subsidy_sats as f64 / 100_000_000.0;
    let percent_issued = (total_issued_btc / MAX_SUPPLY_BTC) * 100.0;

    Ok(Json(SupplyResponse {
        height,
        total_issued_btc,
        max_supply_btc: MAX_SUPPLY_BTC,
        percent_issued,
        current_era,
        current_subsidy_btc,
        eras: build_subsidy_schedule(height),
        is_estimated,
    }))
}
