import { fetchBlock } from "@/app/lib/api";
import {
  formatBytes,
  formatDifficulty,
  formatNumber,
  formatTime,
  shortHash,
} from "@/app/lib/utils";
import Link from "next/link";

export default async function BlockPage({
  params,
}: {
  params: Promise<{ hash: string }>;
}) {
  const { hash } = await params;

  let block;
  try {
    block = await fetchBlock(hash);
  } catch {
    return (
      <div className="py-16 text-center">
        <p className="text-red-400 font-mono">Block not found: {hash}</p>
        <Link href="/" className="text-orange-400 text-sm mt-4 inline-block">
          ← Back to dashboard
        </Link>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex items-center gap-3">
        <Link href="/" className="text-zinc-600 hover:text-zinc-400 text-sm">
          ← Dashboard
        </Link>
        <span className="text-zinc-700">/</span>
        <span className="text-zinc-400 text-sm font-mono">
          Block #{formatNumber(block.height)}
        </span>
      </div>

      <div className="rounded-xl bg-zinc-900 border border-zinc-800 p-6">
        <h1 className="text-lg font-bold text-orange-400 mb-1">
          Block #{formatNumber(block.height)}
        </h1>
        <p className="text-xs font-mono text-zinc-500 break-all">{block.hash}</p>
      </div>

      <div className="grid grid-cols-2 sm:grid-cols-3 gap-3">
        <Field label="Time" value={formatTime(block.time)} />
        <Field label="Transactions" value={formatNumber(block.tx_count)} />
        <Field label="Size" value={formatBytes(block.size)} />
        <Field label="Weight" value={formatNumber(block.weight) + " WU"} />
        {/* Difficulty: the number the block hash must be numerically less than.
            Higher difficulty = more hash attempts needed = more energy spent. */}
        <Field label="Difficulty" value={formatDifficulty(block.difficulty)} />
        {/* Nonce: the field miners iterate billions of times per second.
            When hash(header) < target, they've found a valid block. */}
        <Field label="Nonce" value={formatNumber(block.nonce)} />
        <Field label="Version" value={"0x" + block.version.toString(16)} />
        <Field label="Bits" value={block.bits} />
      </div>

      {/* Merkle root: a single 32-byte commitment to ALL transactions.
          Changing one tx byte changes the Merkle root, changes the block hash,
          and invalidates the proof-of-work — making the chain tamper-evident. */}
      <KeyValue label="Merkle Root" value={block.merkle_root} />
      {block.previous_block_hash && (
        <div>
          <p className="text-xs text-zinc-600 uppercase tracking-widest mb-1">
            Previous block
          </p>
          <Link
            href={`/explorer/block/${block.previous_block_hash}`}
            className="text-sm font-mono text-orange-400 hover:underline break-all"
          >
            {block.previous_block_hash}
          </Link>
        </div>
      )}

      <div>
        <h2 className="text-sm font-semibold text-zinc-400 uppercase tracking-widest mb-3">
          Transactions ({formatNumber(block.tx_count)}, showing first{" "}
          {block.transactions.length})
        </h2>
        <div className="space-y-1.5">
          {block.transactions.map((txid, i) => (
            <Link
              key={txid}
              href={`/explorer/tx/${txid}`}
              className="flex items-center gap-3 rounded-lg bg-zinc-900 border border-zinc-800 px-3 py-2 hover:border-orange-500/50 transition-colors"
            >
              {i === 0 && (
                <span className="text-xs bg-orange-900/40 text-orange-400 px-1.5 py-0.5 rounded font-mono shrink-0">
                  coinbase
                </span>
              )}
              <span className="text-xs font-mono text-zinc-400 truncate">
                {shortHash(txid)}
              </span>
            </Link>
          ))}
        </div>
      </div>
    </div>
  );
}

function Field({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-lg bg-zinc-900 border border-zinc-800 p-3">
      <p className="text-xs text-zinc-600 uppercase tracking-widest mb-1">
        {label}
      </p>
      <p className="text-sm font-mono text-zinc-100">{value}</p>
    </div>
  );
}

function KeyValue({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <p className="text-xs text-zinc-600 uppercase tracking-widest mb-1">
        {label}
      </p>
      <p className="text-sm font-mono text-zinc-400 break-all">{value}</p>
    </div>
  );
}
