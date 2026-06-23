"use client";

import { useState, FormEvent } from "react";
import { useRouter } from "next/navigation";

// A txid is 64 hex chars; a block hash is also 64 hex chars.
// We let the backend tell us which it is — both go to /explorer/tx/:id first
// and the UI shows the result. If the user pastes a vout like "txid:0" we route
// to the UTXO page.
export default function ExplorerSearch() {
  const [query, setQuery] = useState("");
  const router = useRouter();

  function handleSubmit(e: FormEvent) {
    e.preventDefault();
    const q = query.trim();
    if (!q) return;

    // Detect "txid:vout" pattern → UTXO lookup
    const utxoMatch = q.match(/^([0-9a-fA-F]{64}):(\d+)$/);
    if (utxoMatch) {
      router.push(`/explorer/utxo/${utxoMatch[1]}/${utxoMatch[2]}`);
      return;
    }

    // 64-char hex → could be block hash or txid.
    // We try the tx endpoint first; if the server returns an error the page shows it.
    if (/^[0-9a-fA-F]{64}$/.test(q)) {
      router.push(`/explorer/tx/${q}`);
      return;
    }

    // Otherwise treat as block height (numeric)
    if (/^\d+$/.test(q)) {
      router.push(`/explorer/block/height/${q}`);
      return;
    }

    alert("Enter a 64-char txid/block hash, a block height, or txid:vout");
  }

  return (
    <form onSubmit={handleSubmit} className="flex gap-2">
      <input
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        placeholder="txid, block hash, height, or txid:vout"
        className="flex-1 rounded-lg bg-zinc-900 border border-zinc-700 px-4 py-2 text-sm font-mono text-zinc-100 placeholder-zinc-600 focus:outline-none focus:border-orange-500"
      />
      <button
        type="submit"
        className="rounded-lg bg-orange-500 hover:bg-orange-400 px-4 py-2 text-sm font-semibold text-black transition-colors"
      >
        Search
      </button>
    </form>
  );
}
