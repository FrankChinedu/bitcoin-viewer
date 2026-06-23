// The explorer lets you click into any block, transaction, or UTXO and see
// the raw Bitcoin data your node has stored. This is where Bitcoin "clicks":
// you stop reading about how it works and start seeing it directly.
//
// Requires txindex=1 in bitcoin.conf (we enabled this and started a reindex).
// Without txindex, getrawtransaction only works for unconfirmed mempool txs.
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::Serialize;
use std::sync::Arc;

use crate::{AppState, error::AppError};

// ── Block detail ──────────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct BlockDetail {
    pub hash: String,
    pub height: u64,
    // Unix timestamp the miner embedded in the block header.
    // Miners can shift this slightly (within limits) — it's not a precise clock.
    pub time: u64,
    pub difficulty: f64,
    // The nonce is the number miners increment billions of times per second
    // looking for a hash below the current target. Finding a valid nonce IS
    // the proof-of-work — it proves the miner spent real energy on this block.
    pub nonce: u32,
    // Compact representation of the current difficulty target.
    // e.g. "170240c3" encodes the 256-bit number the block hash must be below.
    pub bits: String,
    pub size: usize,
    // Weight in weight units (max 4,000,000 per block).
    // SegWit introduced weight as the official capacity measure: signature data
    // (witness) costs 1 WU/byte, everything else costs 4 WU/byte. This
    // incentivises spending SegWit outputs because signatures are "cheaper".
    pub weight: usize,
    pub tx_count: usize,
    // The Merkle root commits to all transactions in this block.
    // If you change even one byte of any transaction, the Merkle root changes,
    // which changes the block hash, which invalidates the proof-of-work.
    // This is how the chain becomes tamper-evident.
    pub merkle_root: String,
    pub version: i32,
    // None only for the genesis block (block 0) — it has no predecessor.
    pub previous_block_hash: Option<String>,
    // Txids in this block, newest-first. We cap at 100 to keep the response
    // reasonable — large blocks can have thousands of transactions.
    pub transactions: Vec<String>,
}

pub async fn block_handler(
    State(state): State<AppState>,
    // Path extracts the `:hash` segment from the URL automatically.
    // WHY Path<String> not Path<BlockHash>? We parse the string ourselves
    // so we can return a clean 400 error message instead of Axum's generic one.
    Path(hash): Path<String>,
) -> Result<Json<BlockDetail>, AppError> {
    // Parse the hex string into a strongly-typed BlockHash.
    // .parse() uses the FromStr impl on BlockHash — it validates length and hex.
    let block_hash: bitcoincore_rpc::bitcoin::BlockHash = hash
        .parse()
        .map_err(|_| anyhow::anyhow!("invalid block hash: {}", hash))?;

    let rpc = Arc::clone(&state.rpc);
    let block = tokio::task::spawn_blocking(move || rpc.block(&block_hash)).await??;

    Ok(Json(BlockDetail {
        hash: block.hash.to_string(),
        height: block.height as u64,
        time: block.time as u64,
        difficulty: block.difficulty,
        nonce: block.nonce,
        bits: block.bits.clone(),
        size: block.size,
        weight: block.weight,
        tx_count: block.tx.len(),
        merkle_root: block.merkleroot.to_string(),
        // block.version is already i32 from the RPC crate — use it directly.
        version: block.version,
        previous_block_hash: block.previousblockhash.map(|h| h.to_string()),
        // Take up to 100 txids; convert each to a hex string.
        transactions: block.tx.iter().take(100).map(|t| t.to_string()).collect(),
    }))
}

// ── Transaction detail ────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct TxDetail {
    pub txid: String,
    pub size: usize,
    pub vsize: usize,
    // Weight units. Smaller vsize (virtual size) = lower fee for same BTC moved.
    pub weight: usize,
    pub version: u32,
    // Locktime: the transaction is invalid until this block height (or timestamp).
    // Most transactions use 0 (no lock). Used by Lightning and time-locked contracts.
    pub locktime: u32,
    // A coinbase transaction is the first tx in every block. It has no inputs —
    // it creates new Bitcoin from nothing (the block subsidy + fees).
    // Every satoshi in existence traces back to a coinbase transaction.
    pub is_coinbase: bool,
    pub block_hash: Option<String>,
    pub confirmations: Option<u32>,
    pub block_time: Option<u64>,
    pub inputs: Vec<TxInput>,
    pub outputs: Vec<TxOutput>,
}

#[derive(Serialize)]
pub struct TxInput {
    // The UTXO being consumed. None for coinbase inputs.
    pub prev_txid: Option<String>,
    pub prev_vout: Option<u32>,
    // The unlocking script — contains the signature that proves the spender
    // owns the private key corresponding to the address that locked this UTXO.
    // For SegWit inputs this is empty; the proof is in the witness field instead.
    pub script_sig_hex: Option<String>,
    // Sequence is used for RBF (Replace-By-Fee) signalling and timelocks.
    // 0xFFFFFFFE = signals RBF, meaning this tx can be replaced by a higher fee tx.
    pub sequence: u32,
    // SegWit witness data — the signature and public key for P2WPKH/P2WSH inputs.
    // WHY move signatures here? Witness data doesn't count toward the block size
    // limit (only weight), making SegWit transactions cheaper for the same security.
    pub witness: Vec<String>,
    pub is_coinbase: bool,
}

#[derive(Serialize)]
pub struct TxOutput {
    // Output index within this transaction. Referenced as (txid, vout) when spent.
    pub index: u32,
    // Internal Bitcoin unit. All consensus math uses satoshis — never floats.
    pub value_satoshis: u64,
    // Human-readable BTC amount for display only.
    pub value_btc: f64,
    // The locking script type: p2pkh, p2wpkh, p2tr (Taproot), p2sh, etc.
    // This determines what kind of proof is needed to spend this output.
    pub script_type: Option<String>,
    // The receiving address — a human-readable encoding of the locking script.
    // P2WPKH addresses start with bc1q, Taproot with bc1p.
    pub address: Option<String>,
    pub script_pub_key_hex: String,
}

pub async fn tx_handler(
    State(state): State<AppState>,
    Path(txid): Path<String>,
) -> Result<Json<TxDetail>, AppError> {
    let txid: bitcoincore_rpc::bitcoin::Txid = txid
        .parse()
        .map_err(|_| anyhow::anyhow!("invalid txid: {}", txid))?;

    let rpc = Arc::clone(&state.rpc);
    let tx = tokio::task::spawn_blocking(move || rpc.raw_transaction(&txid)).await??;

    // A coinbase transaction has no previous outputs — its first input has
    // a coinbase field instead of a txid+vout reference.
    let is_coinbase = tx.vin.first().map(|i| i.coinbase.is_some()).unwrap_or(false);

    let inputs = tx
        .vin
        .iter()
        .map(|vin| TxInput {
            prev_txid: vin.txid.map(|t| t.to_string()),
            prev_vout: vin.vout,
            script_sig_hex: vin.script_sig.as_ref().map(|s| bytes_to_hex(&s.hex)),
            // sequence is u32 in this crate version — no unwrapping needed.
            sequence: vin.sequence,
            // Witness items are raw bytes — encode to hex for JSON transport.
            witness: vin
                .txinwitness
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .map(|item| bytes_to_hex(item))
                .collect(),
            is_coinbase: vin.coinbase.is_some(),
        })
        .collect();

    let outputs = tx
        .vout
        .iter()
        .map(|vout| {
            let value_satoshis = vout.value.to_sat();
            TxOutput {
                index: vout.n,
                value_satoshis,
                value_btc: vout.value.to_btc(),
                // ScriptPubkeyType is an enum, not a String. Serialize via serde_json
                // to get the snake_case name the RPC originally returned ("p2wpkh" etc).
                script_type: vout.script_pub_key.type_.as_ref().and_then(|t| {
                    serde_json::to_value(t).ok()?.as_str().map(String::from)
                }),
                // Address<NetworkUnchecked> requires .assume_checked() before Display.
                // Safe here — addresses come from Bitcoin Core which already validated them.
                address: vout.script_pub_key.address.clone().map(|a| a.assume_checked().to_string()),
                script_pub_key_hex: bytes_to_hex(&vout.script_pub_key.hex),
            }
        })
        .collect();

    Ok(Json(TxDetail {
        txid: tx.txid.to_string(),
        size: tx.size,
        vsize: tx.vsize,
        // weight field doesn't exist in this crate version — approximate as vsize * 4.
        // For SegWit txs this is slightly off but close enough for display.
        weight: tx.vsize * 4,
        version: tx.version,
        locktime: tx.locktime,
        is_coinbase,
        block_hash: tx.blockhash.map(|h| h.to_string()),
        confirmations: tx.confirmations,
        // blocktime is Option<usize> — cast to u64 for consistent JSON output.
        block_time: tx.blocktime.map(|t| t as u64),
        inputs,
        outputs,
    }))
}

// ── UTXO detail ───────────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct UtxoDetail {
    pub txid: String,
    pub vout: u32,
    pub value_satoshis: u64,
    pub value_btc: f64,
    // How many blocks have been mined on top of the block containing this UTXO.
    // More confirmations = harder to reverse (would require re-mining all those blocks).
    pub confirmations: u32,
    // A coinbase UTXO must wait 100 blocks before it can be spent (maturity rule).
    // This prevents a miner from spending a block reward that might be orphaned.
    pub coinbase: bool,
    pub script_type: Option<String>,
    pub address: Option<String>,
    // If false, this UTXO has been spent and no longer exists in the UTXO set.
    pub is_unspent: bool,
}

pub async fn utxo_handler(
    State(state): State<AppState>,
    // Two path segments extracted as a tuple.
    // URL: /api/explorer/utxo/:txid/:vout
    Path((txid, vout)): Path<(String, u32)>,
) -> Result<Json<UtxoDetail>, AppError> {
    let txid: bitcoincore_rpc::bitcoin::Txid = txid
        .parse()
        .map_err(|_| anyhow::anyhow!("invalid txid: {}", txid))?;

    let rpc = Arc::clone(&state.rpc);
    // get_tx_out returns None if the UTXO has already been spent.
    // WHY is this useful? It lets you verify a payment was received AND
    // confirm it hasn't been double-spent, without trusting any third party.
    // true = include mempool so unconfirmed UTXOs are also checked.
    let result = tokio::task::spawn_blocking(move || rpc.tx_out(&txid, vout, true)).await??;

    match result {
        None => {
            // UTXO is spent — return a minimal response rather than 404.
            // A 404 would suggest the txid/vout combination never existed;
            // "spent" is a different, meaningful state worth communicating.
            Ok(Json(UtxoDetail {
                txid: txid.to_string(),
                vout,
                value_satoshis: 0,
                value_btc: 0.0,
                confirmations: 0,
                coinbase: false,
                script_type: None,
                address: None,
                is_unspent: false,
            }))
        }
        Some(utxo) => Ok(Json(UtxoDetail {
            txid: txid.to_string(),
            vout,
            value_satoshis: utxo.value.to_sat(),
            value_btc: utxo.value.to_btc(),
            confirmations: utxo.confirmations,
            coinbase: utxo.coinbase,
            script_type: utxo.script_pub_key.type_.as_ref().and_then(|t| {
                serde_json::to_value(t).ok()?.as_str().map(String::from)
            }),
            address: utxo
                .script_pub_key
                .address
                .clone()
                .map(|a| a.assume_checked().to_string()),
            is_unspent: true,
        })),
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

// Convert raw bytes to a lowercase hex string.
// WHY not use a hex crate? We already have this capability via format! and
// the standard library — no extra dependency needed for this simple conversion.
fn bytes_to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

// ── 404 for unknown explorer paths ───────────────────────────────────────────

pub async fn not_found() -> impl IntoResponse {
    (StatusCode::NOT_FOUND, "explorer: unknown resource")
}
