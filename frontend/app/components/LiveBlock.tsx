"use client";
// This component is a client component because it uses a WebSocket,
// which is a browser API — not available during server-side rendering.

import { useEffect, useState } from "react";

interface BlockNotification {
  height: number;
  hash: string;
  time: number;
}

export default function LiveBlock() {
  const [latest, setLatest] = useState<BlockNotification | null>(null);
  const [connected, setConnected] = useState(false);

  useEffect(() => {
    const wsUrl =
      process.env.NEXT_PUBLIC_WS_URL ?? "ws://localhost:8000/ws";
    let ws: WebSocket;
    let retryTimer: ReturnType<typeof setTimeout>;

    function connect() {
      ws = new WebSocket(wsUrl);

      ws.onopen = () => setConnected(true);
      ws.onclose = () => {
        setConnected(false);
        // Reconnect after 5s — mirrors the backend ZMQ reconnect delay.
        retryTimer = setTimeout(connect, 5000);
      };
      ws.onmessage = (e) => {
        try {
          setLatest(JSON.parse(e.data as string) as BlockNotification);
        } catch {
          // Non-JSON ping frame — ignore
        }
      };
    }

    connect();
    return () => {
      clearTimeout(retryTimer);
      ws?.close();
    };
  }, []);

  return (
    <div className="flex items-center gap-3 rounded-xl bg-zinc-900 border border-zinc-800 px-4 py-3">
      {/* Pulsing dot — green when connected, gray when not */}
      <span
        className={`w-2 h-2 rounded-full shrink-0 ${
          connected
            ? "bg-green-400 animate-pulse"
            : "bg-zinc-600"
        }`}
      />
      {latest ? (
        <div className="min-w-0">
          <p className="text-xs text-zinc-500 uppercase tracking-widest mb-0.5">
            Latest block
          </p>
          <p className="text-sm font-mono text-zinc-100">
            #{latest.height.toLocaleString()}{" "}
            <span className="text-zinc-500">
              {latest.hash.slice(0, 16)}…
            </span>
          </p>
        </div>
      ) : (
        <p className="text-sm text-zinc-500">
          {connected ? "Waiting for next block…" : "Connecting to node…"}
        </p>
      )}
    </div>
  );
}
