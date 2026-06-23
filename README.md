# bit-learner

A Bitcoin node dashboard built to learn Rust and Bitcoin simultaneously. Every number comes directly from your own full node — no third-party APIs, no trust required.

```
Bitcoin Core Node (JSON-RPC :8332 + ZMQ :28334)
               ↓
     Rust / Axum backend (:8000)
               ↓
     Next.js frontend (:5354)
```

---

## What it shows

| Section | Data |
|---|---|
| **Network** | Peers, sync progress, mempool congestion, relay fee, uptime |
| **Blockchain** | Current height, difficulty, halving countdown, last 5 blocks |
| **UTXO Set** | Total UTXOs, BTC in circulation, set size on disk |
| **Supply** | 21M progress bar, full 33-era issuance schedule |
| **Explorer** | Drill into any block, transaction, or UTXO by ID |
| **Live** | WebSocket push — new block appears within seconds of being mined |

---

## Prerequisites

- Bitcoin Core full node synced (or syncing) on mainnet
- Rust toolchain (`rustup`)
- Node.js ≥ 18 + npm/yarn

---

## Node setup

Add to your `bitcoin.conf` (under `[main]`):

```ini
[main]
txindex=1
coinstatsindex=1
zmqpubrawblock=tcp://127.0.0.1:28334
zmqpubrawtx=tcp://127.0.0.1:28335
```

Then restart Bitcoin Core. `txindex` and `coinstatsindex` require a reindex on first enable — this can take several hours. Check progress:

```bash
bitcoin-cli getindexinfo
```

While the indexes build, the dashboard still loads. Supply figures are estimated from the deterministic issuance schedule and UTXO stats show a syncing notice instead of crashing.

---

## Running locally

### 1. Backend

```bash
cd backend
cp .env.example .env          # edit with your RPC credentials
cargo run
# Listening on http://127.0.0.1:8000
```

**`.env` values:**

```env
BITCOIN_RPC_URL=http://127.0.0.1:8332
BITCOIN_RPC_USER=your_rpc_user
BITCOIN_RPC_PASS=your_rpc_password
BITCOIN_ZMQ_BLOCK=tcp://127.0.0.1:28334
BITCOIN_ZMQ_TX=tcp://127.0.0.1:28335
```

Match `BITCOIN_RPC_USER` / `BITCOIN_RPC_PASS` to `rpcuser` / `rpcpassword` in `bitcoin.conf`.

### 2. Frontend

```bash
cd frontend
npm install
npm run dev
# http://localhost:5354
```

---

## API endpoints

All endpoints are on the Rust backend at `:8000`.

| Method | Path | Description |
|---|---|---|
| GET | `/api/health` | Node reachability check |
| GET | `/api/network` | Peers, mempool, sync, uptime |
| GET | `/api/blockchain` | Height, difficulty, halving, recent blocks |
| GET | `/api/supply` | 21M cap math, issuance schedule |
| GET | `/api/utxo` | UTXO set stats (cached 10 min) |
| GET | `/api/explorer/block/:hash` | Block detail by hash |
| GET | `/api/explorer/tx/:txid` | Transaction detail |
| GET | `/api/explorer/utxo/:txid/:vout` | Single UTXO status |
| WS | `/ws` | Live block push via ZMQ |

---

## Architecture

### Backend (`backend/`)

| File | Role |
|---|---|
| `main.rs` | App entry — builds `AppState`, wires routes, starts ZMQ listener |
| `rpc.rs` | Thin wrapper around `bitcoincore-rpc` — all node calls go here |
| `cache.rs` | SQLite TTL cache for slow calls (`gettxoutsetinfo`) |
| `error.rs` | `AppError` — wraps `anyhow::Error`, implements `IntoResponse` |
| `ws.rs` | ZMQ subscriber + WebSocket broadcast fan-out |
| `routes/network.rs` | Merges `getnetworkinfo` + `getmempoolinfo` + `uptime` |
| `routes/blockchain.rs` | Chain tip + halving math + last 5 blocks |
| `routes/supply.rs` | 21M schedule — computed from height when index is syncing |
| `routes/utxo.rs` | UTXO set stats with graceful syncing fallback |
| `routes/explorer.rs` | Block / tx / UTXO drill-down (requires `txindex=1`) |

**Key patterns:**

- `spawn_blocking` — every `bitcoincore-rpc` call is synchronous; this moves it off Tokio's async threads
- `tokio::join!` — concurrent RPC calls within a handler (no serial waiting)
- `broadcast::channel` — WebSocket fan-out: one ZMQ receiver → N browser clients
- `Arc<BitcoinRpc>` — shared across all handlers without copying the connection

### Frontend (`frontend/`)

Next.js App Router, TypeScript, Tailwind CSS 4, zero chart libraries.

| File | Role |
|---|---|
| `app/page.tsx` | Dashboard — server component, parallel-fetches all sections |
| `app/lib/api.ts` | Typed fetch wrappers + all response interfaces |
| `app/lib/utils.ts` | Formatters: BTC, satoshis, bytes, difficulty, time |
| `app/components/LiveBlock.tsx` | Client component — WebSocket connection + green pulse |
| `app/components/ExplorerSearch.tsx` | Routes by hash / txid / height / `txid:vout` |
| `app/explorer/block/[hash]/page.tsx` | Block detail page |
| `app/explorer/tx/[txid]/page.tsx` | Transaction detail page |
| `app/explorer/utxo/[txid]/[vout]/page.tsx` | UTXO status page |

All dashboard sections are **server components** — data is fetched at render time, no client-side loading states. Only the WebSocket indicator is a client component.

---

## Bitcoin concepts covered

This project was built as a learning exercise. Each data point has a WHY comment in the source explaining the Bitcoin concept behind it:

- **UTXO model** — why there are no "account balances", only coins
- **Halving schedule** — the `>> era` bit-shift that computes exact subsidy
- **Mempool independence** — why two nodes can have different unconfirmed txs
- **Proof-of-work** — what the nonce is and what miners are actually doing
- **SegWit weight units** — why vsize ≠ size and how witness discounting works
- **Merkle root** — how one 32-byte hash commits to every tx in a block
- **Coinbase maturity** — why miners must wait 100 blocks to spend a reward
- **txindex vs coinstatsindex** — which index enables which RPC calls
- **ZMQ vs polling** — why push notifications are ~10 min faster than polling

---

## Stack

| Layer | Technology | Version |
|---|---|---|
| Node interface | Bitcoin Core JSON-RPC | 30.x |
| Backend | Rust (edition 2024) | stable |
| Web framework | Axum | 0.8 |
| Async runtime | Tokio | 1 |
| Bitcoin RPC | bitcoincore-rpc | 0.19 |
| ZMQ | zeromq (pure Rust) | 0.4 |
| Cache | SQLite via sqlx | 0.8 |
| Frontend | Next.js (App Router) | 16 |
| Language | TypeScript | 5 |
| Styling | Tailwind CSS | 4 |
