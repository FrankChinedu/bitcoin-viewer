use axum::{Router, routing::get};
use std::sync::Arc;
use tower_http::cors::CorsLayer;

mod cache;
mod error;
mod routes;
mod rpc;
mod ws;

// AppState is shared across every request handler.
// Arc (Atomic Reference Counted) lets multiple threads hold a reference to
// the same data without copying it. Axum runs handlers concurrently, so
// we need Arc to safely share the RPC client.
#[derive(Clone)]
pub struct AppState {
    // Arc<BitcoinRpc> not BitcoinRpc directly — Clone on AppState just
    // increments the reference count, it doesn't clone the TCP connection.
    pub rpc: Arc<rpc::BitcoinRpc>,
    // Cache is Clone because SqlitePool is internally Arc-backed.
    // No extra Arc wrapper needed — cloning Cache is already cheap.
    pub cache: cache::Cache,
    // broadcast::Sender is Clone and cheap to copy — it's just an Arc to the
    // channel's internal state. Each WebSocket handler calls .subscribe() on
    // their clone to get an independent Receiver.
    pub block_sender: tokio::sync::broadcast::Sender<ws::BlockNotification>,
}

// #[tokio::main] transforms main() into an async entry point.
// Tokio is the async runtime — it schedules and drives async tasks.
// Without it, .await wouldn't work anywhere in the program.
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load .env file into environment variables.
    // .ok() ignores the error if .env doesn't exist — env vars set in the
    // shell (e.g. from .zshrc) will still work without a .env file.
    dotenvy::dotenv().ok();

    // Initialize structured logging. RUST_LOG=debug or RUST_LOG=info
    // controls verbosity. tracing is the standard for async Rust logging
    // because it understands tasks and spans, not just single-threaded lines.
    tracing_subscriber::fmt::init();

    // Build the shared RPC client once at startup, then hand it to every handler.
    let rpc = Arc::new(rpc::BitcoinRpc::new()?);
    // Initialize the SQLite cache. Creates cache.db in the working directory
    // if it doesn't exist yet. This is async because sqlx uses async I/O.
    let cache = cache::Cache::new().await?;

    // Create the broadcast channel for new-block WebSocket notifications.
    // create_channel() returns only the Sender; each WebSocket client gets
    // its own Receiver by calling .subscribe() at connection time.
    let block_sender = ws::create_channel();

    let state = AppState { rpc: Arc::clone(&rpc), cache, block_sender: block_sender.clone() };

    // Spawn the ZMQ listener as a background task.
    // WHY tokio::spawn? The listener runs an infinite loop — if we awaited it
    // here we'd block main() forever. spawn() runs it concurrently alongside
    // the HTTP server on the Tokio thread pool.
    let zmq_addr = std::env::var("BITCOIN_ZMQ_BLOCK")
        .unwrap_or_else(|_| "tcp://127.0.0.1:28334".into());
    tokio::spawn(ws::start_zmq_listener(block_sender, Arc::clone(&rpc), zmq_addr));

    let app = Router::new()
        // Health check — returns raw blockchain info, useful during development
        // to confirm the backend can reach the node before building the UI.
        .route("/api/health", get(routes::network::health))
        .route("/api/network", get(routes::network::handler))
        .route("/api/blockchain", get(routes::blockchain::handler))
        .route("/api/supply", get(routes::supply::handler))
        .route("/api/utxo", get(routes::utxo::handler))
        // Explorer: drill into any block, transaction, or UTXO by ID.
        // These require txindex=1 (reindex running — check with `bitcoin-cli getindexinfo`).
        // WHY {param} not :param? Axum 0.8 switched to RFC 6570 URI template syntax.
        // The old colon style panics at startup — the router validates this at init time.
        .route("/api/explorer/block/{hash}", get(routes::explorer::block_handler))
        .route("/api/explorer/tx/{txid}", get(routes::explorer::tx_handler))
        .route("/api/explorer/utxo/{txid}/{vout}", get(routes::explorer::utxo_handler))
        // WebSocket endpoint — browsers connect here to receive live block updates.
        .route("/ws", get(ws::ws_handler))
        // with_state wires AppState into every handler in this router.
        .with_state(state)
        // CorsLayer::permissive allows the Next.js dev server (localhost:3000)
        // to call this backend (localhost:8000) during development.
        // Tighten this for production.
        .layer(CorsLayer::permissive());

    let addr = "127.0.0.1:8000";
    tracing::info!("Backend listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
