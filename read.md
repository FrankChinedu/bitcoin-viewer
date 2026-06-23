# Bit-Learner: Bitcoin Node Dashboard — Plan

## Core Idea

A 3-tier web app. Your browser talks to a local Rust server, which talks to your Bitcoin Core node via its built-in RPC interface. Every number on screen comes directly from your node.

```
Bitcoin Core Node (JSON-RPC :8332)
           ↓
  Rust Backend (:8000)
           ↓
  Next.js Frontend (:3000)
```

---

## Technology Decisions

| Layer | Choice | Why |
|---|---|---|
| Node interface | Bitcoin Core JSON-RPC | Native — no third-party dependency |
| Backend language | Rust | Memory safe, fast, strong Bitcoin ecosystem |
| Backend framework | Axum | Async, WebSocket support built-in, Tokio-native |
| RPC client | `bitcoincore-rpc` crate | Standard Rust crate for Bitcoin Core RPC |
| Async runtime | Tokio | Underpins Axum, handles concurrent RPC calls |
| Serialization | `serde` + `serde_json` | Zero-cost, derive-based JSON handling |
| Frontend language | TypeScript | Catches mistakes early on a data-heavy UI |
| Frontend framework | Next.js (App Router) | File-based routing, React Server Components, easy API proxying |
| Styling | TailwindCSS | Dark mode, utility-first, fast to iterate |
| Charts (standard) | Recharts | Supply curve, difficulty over time |
| Charts (custom) | D3.js | UTXO age/size distributions (complex shapes) |
| Real-time push | WebSockets (Axum native) | New blocks & mempool updates live |
| Cache | SQLite via `sqlx` | `gettxoutsetinfo` can take 20+ min — cache it |

---

## Project Structure

```
bit-learner/
├── backend/
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs              # Axum entry point, router setup
│       ├── rpc.rs               # Bitcoin Core RPC client wrapper
│       ├── cache.rs             # SQLite caching layer (sqlx)
│       ├── ws.rs                # WebSocket broadcaster (new blocks)
│       └── routes/
│           ├── mod.rs
│           ├── network.rs       # Peers, mempool, uptime
│           ├── blockchain.rs    # Blocks, difficulty, halving
│           ├── utxo.rs          # UTXO set stats & distributions
│           ├── supply.rs        # Coins mined, remaining, schedule
│           └── explorer.rs      # Tx / block / UTXO drill-down
├── frontend/
│   ├── app/
│   │   ├── layout.tsx           # Root layout, global styles
│   │   ├── page.tsx             # Dashboard home
│   │   └── explorer/
│   │       ├── block/[hash]/
│   │       │   └── page.tsx     # Block detail page
│   │       ├── tx/[txid]/
│   │       │   └── page.tsx     # Transaction detail page
│   │       └── utxo/[txid]/
│   │           └── page.tsx     # UTXO detail page
│   ├── components/
│   │   ├── Network/
│   │   ├── Blockchain/
│   │   ├── UTXOs/
│   │   ├── Supply/
│   │   └── Explorer/
│   └── hooks/
│       ├── useWebSocket.ts
│       └── useNodeData.ts
└── read.md
```

---

## Dashboard Sections & RPC Methods

| Section | Bitcoin Core RPC Methods |
|---|---|
| Network | `getnetworkinfo`, `getpeerinfo`, `getmempoolinfo`, `getuptime` |
| Blockchain | `getblockchaininfo`, `getblock`, `getblockhash` |
| UTXOs | `gettxoutsetinfo`, `scantxoutset` |
| Supply | `gettxoutsetinfo` + subsidy schedule math |
| Education / Explorer | `getrawtransaction`, `getblock(hash, verbosity=2)`, `gettxout` |

---

## Node Prerequisite

`bitcoin.conf` must have:

```
txindex=1          # required for Explorer section (arbitrary tx lookup)
rpcuser=...
rpcpassword=...
rpcallowip=127.0.0.1
```

Without `txindex=1`, the explorer can only look up wallet transactions, not any arbitrary transaction on-chain.

---

## UI Aesthetic

Dark background, monospace font for raw data, orange Bitcoin accent color for highlights. Feels like reading directly from the chain, not from a polished website.

---

## Next Steps (Ordered)

### Phase 0 — Verify your node is reachable
Before writing a single line of code, confirm RPC works from your machine:

```bash
bitcoin-cli -rpcuser=YOUR_USER -rpcpassword=YOUR_PASS getblockchaininfo
```

If it returns JSON, you're ready. If not, check `bitcoin.conf` has `rpcuser`, `rpcpassword`, `rpcallowip=127.0.0.1`, and `txindex=1`. Restart the node after any config change.

---

### Phase 1 — Scaffold the project

```bash
cargo new backend --name bit-learner-api   # Rust backend
npx create-next-app@latest frontend --typescript --tailwind --app  # Next.js frontend
```

**What you learn (Rust):** Cargo is Rust's build tool and package manager. `Cargo.toml` is where you declare dependencies (called *crates*). Every Rust project compiles to a single binary — no runtime needed.

---

### Phase 2 — Build the RPC layer (`rpc.rs`)

Connect Rust to your Bitcoin node. One function: call `getblockchaininfo`, deserialize the JSON response into a Rust struct, return it.

**What you learn (Rust):**
- `struct` — how Rust defines data shapes
- `#[derive(Deserialize)]` — serde macro that auto-generates JSON parsing code for you
- `Result<T, E>` — Rust has no exceptions. Every function that can fail returns `Result`. You handle errors explicitly or the code won't compile.
- `async/await` — Rust async works like JavaScript async but with zero runtime overhead

**What you learn (Bitcoin):** The RPC interface is how every tool (wallets, explorers, miners) talks to a Bitcoin node. It's a simple HTTP server that accepts JSON commands and returns JSON responses.

---

### Phase 3 — Network route (`network.rs`)

Expose `/api/network` returning peer count, mempool size, node version, uptime.

**What you learn (Rust):**
- Axum `Router` and handler functions — functions that receive an HTTP request and return a response
- `Json<T>` extractor/responder — serialize your struct directly to HTTP JSON
- `thiserror` crate — clean, ergonomic error types

**What you learn (Bitcoin):** The mempool is not stored on any server — every node keeps its own copy. Two nodes can have different mempools. Peers are other nodes your node has open TCP connections with.

---

### Phase 4 — Blockchain route (`blockchain.rs`)

Latest blocks, current difficulty, halving countdown.

**What you learn (Rust):**
- Calling multiple RPC methods and combining results
- Integer arithmetic with `u64` and `i64` — Rust is explicit about number sizes
- Halving math: `blocks_until_halving = 210_000 - (current_height % 210_000)`

**What you learn (Bitcoin):** Difficulty is not a fixed number — it's a target hash value. Every 2,016 blocks the protocol computes the actual time taken vs expected (20,160 minutes) and adjusts. If blocks came too fast, difficulty rises. This is why Bitcoin's issuance stays predictable regardless of how much hardware is mining.

---

### Phase 5 — Supply route (`supply.rs`)

Coins mined, coins remaining, block subsidy per era.

**What you learn (Rust):**
- Writing pure functions that compute values from math
- Pattern matching with `match` — Rust's switch statement, but exhaustive (compiler forces you to handle every case)

**What you learn (Bitcoin):** The subsidy started at 50 BTC per block. It halves every 210,000 blocks. The total supply converges to 21,000,000 BTC as a geometric series: `50 * 210,000 * (1 + 0.5 + 0.25 + ...) = 21,000,000`. This is math, not policy.

---

### Phase 6 — UTXO route (`utxo.rs`)

Total UTXO count, total supply in UTXOs, age and size distributions.

**What you learn (Rust):**
- SQLite with `sqlx` — async database queries
- Caching pattern: check cache first, if stale call RPC, store result
- `tokio::spawn` — run a slow task in the background without blocking the server

**What you learn (Bitcoin):** Bitcoin has no accounts or balances. The ledger is a set of *unspent outputs* — discrete coins. When you "send Bitcoin" you consume one or more UTXOs and create new ones. Your wallet balance is the sum of UTXOs your private keys can sign. This model makes validation simple: a node just checks that each input references a real unspent output.

---

### Phase 7 — Explorer route (`explorer.rs`)

Drill into any transaction, block, or UTXO by ID.

**What you learn (Rust):**
- Axum path extractors: `Path(txid): Path<String>`
- Nested structs and enums for complex JSON shapes

**What you learn (Bitcoin):** A raw transaction contains: inputs (references to UTXOs being spent + signatures), outputs (new UTXOs being created + locking scripts), version, and locktime. There is no sender name — just a cryptographic proof that the spender knows the private key corresponding to the public key that locked the coin.

---

### Phase 8 — WebSockets (`ws.rs`)

Push new block events to the frontend in real time.

**What you learn (Rust):**
- `Arc<Mutex<T>>` — shared state across async tasks. `Arc` = shared ownership, `Mutex` = one writer at a time. This is how Rust enforces thread safety at compile time.
- `tokio::sync::broadcast` — a channel that fans out one message to many listeners
- Axum WebSocket upgrade handler

**What you learn (Bitcoin):** Nodes learn about new blocks from peers via the `inv` (inventory) message protocol. Your node verifies the block independently before accepting it — it doesn't trust the peer.

---

### Phase 9 — Next.js frontend

Connect the dashboard to the Rust API, add charts, wire up WebSockets.

Sections build in this order: Network → Blockchain → Supply → UTXOs → Explorer.

---

## Key Notes

- **`gettxoutsetinfo` is slow** (~20 min on a full node). SQLite cache solves this — fetch once, store with timestamp, serve from cache until stale.
- **UTXO distributions** are the hardest section. Age/size breakdowns require `scantxoutset` with descriptor queries or dumping and parsing the full UTXO set offline.
- **WebSockets** make the dashboard feel alive — new block arrives, block count, halving countdown, and supply numbers all update in real time.
