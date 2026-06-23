use anyhow::{Context, Result};
use bitcoincore_rpc::{Auth, Client, RpcApi};

// All Bitcoin RPC calls go through this struct.
// Wrapping the raw Client lets us add caching, retries, or logging later
// without touching any route handler.
pub struct BitcoinRpc {
    inner: Client,
}

impl BitcoinRpc {
    pub fn new() -> Result<Self> {
        // dotenvy loads .env before main() calls this, so these vars are set.
        let url = std::env::var("BITCOIN_RPC_URL")
            .unwrap_or_else(|_| "http://127.0.0.1:8332".into());

        // .context() attaches a human-readable message to the error
        // instead of just "environment variable not found".
        let user = std::env::var("BITCOIN_RPC_USER").context("BITCOIN_RPC_USER not set")?;
        let pass = std::env::var("BITCOIN_RPC_PASS").context("BITCOIN_RPC_PASS not set")?;

        // UserPass auth matches bitcoin.conf: rpcuser + rpcpassword.
        // The alternative is cookie auth, but that requires filesystem access
        // to the node's data directory which we want to avoid.
        let client = Client::new(&url, Auth::UserPass(user, pass))
            .context("Cannot connect to Bitcoin Core RPC — is the node running?")?;

        Ok(Self { inner: client })
    }

    // ── Blockchain ────────────────────────────────────────────────────────────

    // Returns chain, block height, difficulty, sync progress, and more.
    // This is the canonical "is the node healthy?" call.
    pub fn blockchain_info(&self) -> Result<bitcoincore_rpc::json::GetBlockchainInfoResult> {
        self.inner.get_blockchain_info().map_err(Into::into)
    }

    // Current tip height. Cheap — no disk reads beyond the block index.
    pub fn block_count(&self) -> Result<u64> {
        self.inner.get_block_count().map_err(Into::into)
    }

    // ── Network ───────────────────────────────────────────────────────────────

    // Returns node version, subversion string (user agent), and relay fee.
    pub fn network_info(&self) -> Result<bitcoincore_rpc::json::GetNetworkInfoResult> {
        self.inner.get_network_info().map_err(Into::into)
    }

    // Returns one entry per open peer connection: IP, services, ping time, etc.
    // Bitcoin has no central directory of peers — your node discovers them
    // through a gossip protocol, so this list changes constantly.
    pub fn peer_info(&self) -> Result<Vec<bitcoincore_rpc::json::GetPeerInfoResult>> {
        self.inner.get_peer_info().map_err(Into::into)
    }

    // Returns mempool size (tx count), total bytes, and minimum fee rate.
    // Each node maintains its own mempool independently — there is no global
    // shared mempool. Two nodes can have different unconfirmed transactions.
    pub fn mempool_info(&self) -> Result<bitcoincore_rpc::json::GetMempoolInfoResult> {
        self.inner.get_mempool_info().map_err(Into::into)
    }

    // How long the node process has been running, in seconds.
    pub fn uptime(&self) -> Result<u64> {
        self.inner.uptime().map_err(Into::into)
    }

    // ── UTXO Set ──────────────────────────────────────────────────────────────

    // Returns total UTXOs, total BTC in circulation, and disk size of the set.
    // WARNING: without coinstatsindex=1 in bitcoin.conf this takes ~20 minutes
    // because it has to scan every UTXO on disk. We added coinstatsindex=1
    // during setup specifically so this call returns instantly.
    pub fn tx_out_set_info(&self) -> Result<bitcoincore_rpc::json::GetTxOutSetInfoResult> {
        // None, None, None = default hash type, current chain tip, use coinstatsindex if available
        self.inner
            .get_tx_out_set_info(None, None, None)
            .map_err(Into::into)
    }

    // ── Explorer ──────────────────────────────────────────────────────────────

    // Fetch a raw decoded transaction by txid.
    // Requires txindex=1 in bitcoin.conf — without it Bitcoin Core only indexes
    // wallet transactions, not every transaction on the chain.
    pub fn raw_transaction(
        &self,
        txid: &bitcoincore_rpc::bitcoin::Txid,
    ) -> Result<bitcoincore_rpc::json::GetRawTransactionResult> {
        // true = return decoded JSON, false = raw hex bytes
        self.inner
            .get_raw_transaction_info(txid, None)
            .map_err(Into::into)
    }

    // Fetch a block with transactions decoded.
    pub fn block(
        &self,
        hash: &bitcoincore_rpc::bitcoin::BlockHash,
    ) -> Result<bitcoincore_rpc::json::GetBlockResult> {
        self.inner.get_block_info(hash).map_err(Into::into)
    }

    // Convert a block height to its hash, then pass that to block().
    // Bitcoin Core indexes blocks by hash, not by height — height is derived.
    pub fn block_hash(&self, height: u64) -> Result<bitcoincore_rpc::bitcoin::BlockHash> {
        self.inner.get_block_hash(height).map_err(Into::into)
    }

    // Check if a specific UTXO (txid + output index) still exists unspent.
    // Returns None if the output has already been spent — not an error, just gone.
    // include_mempool=true also checks unconfirmed UTXOs in the mempool.
    pub fn tx_out(
        &self,
        txid: &bitcoincore_rpc::bitcoin::Txid,
        vout: u32,
        include_mempool: bool,
    ) -> Result<Option<bitcoincore_rpc::json::GetTxOutResult>> {
        self.inner
            .get_tx_out(txid, vout, Some(include_mempool))
            .map_err(Into::into)
    }
}
