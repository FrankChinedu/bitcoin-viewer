// WebSocket layer: receives new block notifications from Bitcoin Core via ZMQ
// and pushes them in real time to every connected browser client.
//
// Architecture:
//
//   Bitcoin Core ──ZMQ rawblock──► zmq_loop (background task)
//                                        │
//                              broadcast::Sender<BlockNotification>
//                                        │
//                              ┌─────────┴──────────┐
//                        ws client 1          ws client N
//                      (each holds a          (each holds a
//                      broadcast::Receiver)   broadcast::Receiver)
//
// WHY ZMQ instead of polling the RPC?
// ZMQ is a push socket — Bitcoin Core sends the notification the instant a new
// block is accepted, with ~zero latency. Polling the RPC every N seconds means
// the dashboard is on average N/2 seconds behind the chain.
//
// WHY broadcast channel instead of Arc<Mutex<Vec<Sender>>>?
// tokio::sync::broadcast is designed exactly for fan-out: one producer, many
// consumers. Each WebSocket handler gets its own Receiver by calling .subscribe().
// The channel handles synchronisation internally — no Mutex needed.
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use axum::response::IntoResponse;
use serde::Serialize;
use tokio::sync::broadcast;
use zeromq::{Socket, SocketRecv, SubSocket};

// bitcoincore_rpc re-exports the bitcoin crate it depends on. Aliasing it here
// lets us write `bitcoin::` throughout this file without adding a separate
// dependency — guarantees we use the exact same version the RPC crate expects.
use bitcoincore_rpc::bitcoin;

use crate::{AppState, rpc::BitcoinRpc};

// ── Notification type ─────────────────────────────────────────────────────────

// Clone: broadcast channel requires Clone so it can give each receiver a copy.
// Serialize: we JSON-encode this before sending over the WebSocket wire.
#[derive(Clone, Serialize)]
pub struct BlockNotification {
    pub height: u64,
    pub hash: String,
    // Unix timestamp from the block header — when the miner said they found it.
    pub time: u64,
}

// ── Channel factory ───────────────────────────────────────────────────────────

// Called once in main() to create the broadcast channel.
// Returns only the Sender — we hand this to AppState.
// Receivers are created on-demand by each WebSocket handler via .subscribe().
// WHY capacity 16? If 16 blocks arrive before any receiver reads them, old
// messages are dropped and receivers get a RecvError::Lagged. At ~1 block/10min
// this would only happen if a client were connected but not reading for 160min.
pub fn create_channel() -> broadcast::Sender<BlockNotification> {
    broadcast::channel(16).0
}

// ── ZMQ listener ─────────────────────────────────────────────────────────────

// Spawned as a background Tokio task at server startup.
// Runs forever — reconnects automatically if ZMQ drops.
pub async fn start_zmq_listener(
    sender: broadcast::Sender<BlockNotification>,
    rpc: Arc<BitcoinRpc>,
    zmq_addr: String,
) {
    loop {
        match zmq_loop(&sender, &rpc, &zmq_addr).await {
            Ok(()) => {}
            Err(e) => {
                // Don't crash the server on ZMQ failure — just log and retry.
                // Common causes: Bitcoin Core restarting, ZMQ port not yet open.
                tracing::error!("ZMQ listener error: {:#}. Reconnecting in 5s…", e);
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }
}

async fn zmq_loop(
    sender: &broadcast::Sender<BlockNotification>,
    rpc: &Arc<BitcoinRpc>,
    zmq_addr: &str,
) -> Result<()> {
    let mut socket = SubSocket::new();

    // connect() is non-blocking — it returns before the connection is established.
    // The actual TCP handshake happens lazily when the first message is received.
    socket
        .connect(zmq_addr)
        .await
        .context("ZMQ connect failed")?;

    // Subscribe to the "rawblock" topic.
    // Bitcoin Core sends three frames per new block on this topic:
    //   frame 0: topic name bytes ("rawblock")
    //   frame 1: raw serialised block bytes (full block, can be ~2MB)
    //   frame 2: 4-byte little-endian sequence number (wraps around at u32::MAX)
    socket
        .subscribe("rawblock")
        .await
        .context("ZMQ subscribe failed")?;

    tracing::info!("ZMQ listener connected to {}", zmq_addr);

    loop {
        // recv() blocks until a new block arrives — typically every ~10 minutes.
        let msg = socket.recv().await.context("ZMQ recv failed")?;

        // Frame 1 = raw block bytes. We only need the first 80 bytes (the header).
        // The block header contains: version, prev_hash, merkle_root, time, bits, nonce.
        // Height is NOT in the header (it's in the coinbase tx), so we fetch it via RPC.
        let block_bytes = msg.get(1).context("ZMQ message missing block frame")?;

        if block_bytes.len() < 80 {
            tracing::warn!("ZMQ rawblock frame too short ({} bytes), skipping", block_bytes.len());
            continue;
        }

        // Deserialize the 80-byte block header using the bitcoin crate.
        // WHY partial? The full block is in block_bytes, but Header is only 80 bytes.
        // deserialize_partial reads exactly what Header needs and ignores the rest.
        let (header, _) =
            bitcoin::consensus::encode::deserialize_partial::<bitcoin::block::Header>(block_bytes)
                .context("Failed to parse block header")?;

        let hash = header.block_hash().to_string();
        let time = header.time as u64;

        // Get block height via RPC. spawn_blocking because the RPC call is sync.
        // WHY not parse height from the coinbase? We'd need to decode the coinbase
        // scriptSig (a BIP 34 push) — more code for something a cheap RPC call gives us.
        let rpc_clone = Arc::clone(rpc);
        let height = tokio::task::spawn_blocking(move || rpc_clone.block_count())
            .await
            .context("spawn_blocking panicked")??;

        let notification = BlockNotification { height, hash, time };

        // send() returns Err(SendError) only when there are zero active receivers.
        // That's normal when no browser tabs are open — not a problem.
        if let Err(_) = sender.send(notification) {
            tracing::debug!("No WebSocket clients connected; block notification dropped");
        }
    }
}

// ── WebSocket handler ─────────────────────────────────────────────────────────

// Axum calls this when a client hits GET /ws with an Upgrade: websocket header.
// WebSocketUpgrade is an extractor that handles the HTTP→WebSocket handshake.
pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> impl IntoResponse {
    // on_upgrade completes the handshake and hands us a live WebSocket.
    // The closure runs as a new async task — ws_handler returns immediately.
    ws.on_upgrade(|socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: AppState) {
    // Each handler gets its own Receiver — a fresh subscription to the broadcast.
    // Messages sent before this subscribe() call are NOT received (no backfill).
    // The client will get the next block that arrives after they connect.
    let mut rx = state.block_sender.subscribe();

    loop {
        // tokio::select! races two futures and runs whichever resolves first.
        // WHY select! here? We need to both wait for new blocks AND send periodic
        // pings to detect silent disconnects (NAT timeouts, closed browser tabs).
        tokio::select! {
            // ── New block from ZMQ ────────────────────────────────────────────
            result = rx.recv() => {
                match result {
                    Ok(notification) => {
                        let json = match serde_json::to_string(&notification) {
                            Ok(j) => j,
                            Err(e) => {
                                tracing::error!("Failed to serialize block notification: {}", e);
                                continue;
                            }
                        };
                        // If send fails the client has disconnected — exit cleanly.
                        if socket.send(Message::Text(json.into())).await.is_err() {
                            break;
                        }
                    }
                    // Lagged means this receiver missed some messages because it
                    // wasn't reading fast enough. Not a fatal error — we just
                    // continue and receive the next available message.
                    Err(broadcast::error::RecvError::Lagged(n)) => {
                        tracing::warn!("WebSocket client lagged, missed {} block(s)", n);
                    }
                    // Closed means the Sender was dropped (server shutting down).
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }

            // ── Keepalive ping every 30 seconds ──────────────────────────────
            // WHY? TCP connections through NAT/proxies silently die if no data
            // flows. A ping makes the client respond with a pong, confirming
            // it's still there. If the send fails, the client is gone.
            _ = tokio::time::sleep(Duration::from_secs(30)) => {
                if socket.send(Message::Ping(vec![].into())).await.is_err() {
                    break;
                }
            }
        }
    }

    tracing::debug!("WebSocket client disconnected");
}
