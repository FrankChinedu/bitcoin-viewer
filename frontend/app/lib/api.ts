// All API types mirror the Rust structs in backend/src/routes/*.rs.
// Keeping them here makes TS catch mismatches when the backend changes.

const BASE = process.env.NEXT_PUBLIC_API_URL ?? "http://localhost:8000";

// ── Shared fetch helper ───────────────────────────────────────────────────────

async function get<T>(path: string): Promise<T> {
  // next: { revalidate: 0 } means no caching — every page render fetches fresh data.
  // For a node dashboard we always want live data, not a stale snapshot.
  const res = await fetch(`${BASE}${path}`, { next: { revalidate: 0 } });
  if (!res.ok) throw new Error(`${path} returned ${res.status}`);
  return res.json() as Promise<T>;
}

// ── Types ─────────────────────────────────────────────────────────────────────

export interface NetworkData {
  version: number;
  subversion: string;
  connections: number;
  mempool_tx_count: number;
  mempool_bytes: number;
  relay_fee_btc: number;
  uptime_secs: number;
  sync_progress: number;
}

export interface BlockSummary {
  height: number;
  hash: string;
  time: number;
  tx_count: number;
  size: number;
  weight: number;
}

export interface HalvingInfo {
  halving_number: number;
  blocks_until_next: number;
  current_subsidy_btc: number;
  next_halving_height: number;
}

export interface BlockchainData {
  height: number;
  difficulty: number;
  median_time: number;
  chain: string;
  pruned: boolean;
  recent_blocks: BlockSummary[];
  halving: HalvingInfo;
}

export interface EraInfo {
  era: number;
  subsidy_btc: number;
  start_height: number;
  end_height: number;
  total_btc: number;
  already_mined: boolean;
}

export interface SupplyData {
  height: number;
  total_issued_btc: number;
  max_supply_btc: number;
  percent_issued: number;
  current_era: number;
  current_subsidy_btc: number;
  eras: EraInfo[];
  // true when coinstatsindex is still syncing; total_issued_btc is a
  // schedule-computed estimate rather than the exact UTXO set sum.
  is_estimated: boolean;
}

export interface UtxoData {
  height: number;
  best_block: string;
  total_utxos: number;
  total_btc: number;
  utxo_set_size_mb: number;
  transactions: number;
  from_cache: boolean;
  snapshot_time: number;
  // true when coinstatsindex is still building; numeric fields are 0.
  index_syncing: boolean;
}

// ── Explorer types ────────────────────────────────────────────────────────────

export interface BlockDetail {
  hash: string;
  height: number;
  time: number;
  difficulty: number;
  nonce: number;
  bits: string;
  size: number;
  weight: number;
  tx_count: number;
  merkle_root: string;
  version: number;
  previous_block_hash: string | null;
  transactions: string[];
}

export interface TxInput {
  prev_txid: string | null;
  prev_vout: number | null;
  script_sig_hex: string | null;
  sequence: number;
  witness: string[];
  is_coinbase: boolean;
}

export interface TxOutput {
  index: number;
  value_satoshis: number;
  value_btc: number;
  script_type: string | null;
  address: string | null;
  script_pub_key_hex: string;
}

export interface TxDetail {
  txid: string;
  size: number;
  vsize: number;
  weight: number;
  version: number;
  locktime: number;
  is_coinbase: boolean;
  block_hash: string | null;
  confirmations: number | null;
  block_time: number | null;
  inputs: TxInput[];
  outputs: TxOutput[];
}

export interface UtxoDetail {
  txid: string;
  vout: number;
  value_satoshis: number;
  value_btc: number;
  confirmations: number;
  coinbase: boolean;
  script_type: string | null;
  address: string | null;
  is_unspent: boolean;
}

// ── Fetch functions ───────────────────────────────────────────────────────────

export const fetchNetwork = () => get<NetworkData>("/api/network");
export const fetchBlockchain = () => get<BlockchainData>("/api/blockchain");
export const fetchSupply = () => get<SupplyData>("/api/supply");
export const fetchUtxo = () => get<UtxoData>("/api/utxo");

export const fetchBlock = (hash: string) =>
  get<BlockDetail>(`/api/explorer/block/${hash}`);
export const fetchTx = (txid: string) =>
  get<TxDetail>(`/api/explorer/tx/${txid}`);
export const fetchUtxoDetail = (txid: string, vout: number) =>
  get<UtxoDetail>(`/api/explorer/utxo/${txid}/${vout}`);
