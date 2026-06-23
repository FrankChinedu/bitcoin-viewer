import { fetchTx } from "@/app/lib/api";
import {
  formatBtc,
  formatBytes,
  formatNumber,
  formatTime,
  shortHash,
} from "@/app/lib/utils";
import Link from "next/link";

export default async function TxPage({
  params,
}: {
  params: Promise<{ txid: string }>;
}) {
  const { txid } = await params;

  let tx;
  try {
    tx = await fetchTx(txid);
  } catch {
    // The user may have pasted a block hash — suggest the block explorer.
    return (
      <div className="py-16 text-center space-y-3">
        <p className="text-red-400 font-mono text-sm">
          Transaction not found: {shortHash(txid)}
        </p>
        <p className="text-zinc-600 text-sm">
          Is this a block hash?{" "}
          <Link
            href={`/explorer/block/${txid}`}
            className="text-orange-400 hover:underline"
          >
            Try block explorer →
          </Link>
        </p>
        <Link href="/" className="text-zinc-500 text-sm inline-block mt-2">
          ← Dashboard
        </Link>
      </div>
    );
  }

  // Total output value — the sum of all output amounts.
  // For non-coinbase txs: inputs ≈ outputs + fee (fee is implicit, not a field).
  const totalOut = tx.outputs.reduce((s, o) => s + o.value_btc, 0);

  return (
    <div className="space-y-6">
      <div className="flex items-center gap-3 flex-wrap">
        <Link href="/" className="text-zinc-600 hover:text-zinc-400 text-sm">
          ← Dashboard
        </Link>
        <span className="text-zinc-700">/</span>
        <span className="text-zinc-400 text-sm font-mono">Transaction</span>
        {tx.block_hash && (
          <>
            <span className="text-zinc-700">/</span>
            <Link
              href={`/explorer/block/${tx.block_hash}`}
              className="text-orange-400 text-sm hover:underline"
            >
              Block ↗
            </Link>
          </>
        )}
      </div>

      <div className="rounded-xl bg-zinc-900 border border-zinc-800 p-6">
        <div className="flex items-start gap-3 flex-wrap">
          <h1 className="text-sm font-bold text-zinc-400 uppercase tracking-widest">
            Transaction
          </h1>
          {tx.is_coinbase && (
            <span className="text-xs bg-orange-900/40 text-orange-400 px-2 py-0.5 rounded font-mono">
              coinbase
            </span>
          )}
          {tx.confirmations !== null && (
            <span className="text-xs bg-zinc-800 text-zinc-400 px-2 py-0.5 rounded font-mono">
              {formatNumber(tx.confirmations)} confirmations
            </span>
          )}
        </div>
        <p className="text-xs font-mono text-zinc-500 mt-2 break-all">{tx.txid}</p>
      </div>

      <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
        <Field label="Size" value={formatBytes(tx.size)} />
        {/* vsize (virtual size) is what determines fees in SegWit.
            Formula: (non-witness bytes × 4 + witness bytes) / 4
            This makes SegWit inputs cheaper than legacy inputs per byte of block capacity. */}
        <Field label="vSize" value={`${formatNumber(tx.vsize)} vB`} />
        <Field label="Weight" value={`${formatNumber(tx.weight)} WU`} />
        <Field label="Total Out" value={formatBtc(totalOut)} />
        <Field label="Version" value={String(tx.version)} />
        {/* Locktime 0 = can be mined immediately.
            Locktime > 500M = Unix timestamp; below = block height.
            Used in Lightning channel contracts and timelocked withdrawals. */}
        <Field label="Locktime" value={String(tx.locktime)} />
        {tx.block_time && (
          <Field label="Block Time" value={formatTime(tx.block_time)} />
        )}
      </div>

      {/* ── Inputs ────────────────────────────────────────────────────────────── */}
      <div>
        <SectionHeader title={`Inputs (${tx.inputs.length})`} />
        <div className="space-y-2">
          {tx.inputs.map((inp, i) => (
            <div
              key={i}
              className="rounded-lg bg-zinc-900 border border-zinc-800 p-4"
            >
              {inp.is_coinbase ? (
                <div>
                  <span className="text-xs bg-orange-900/40 text-orange-400 px-2 py-0.5 rounded font-mono">
                    coinbase — new Bitcoin created here
                  </span>
                  {/* The coinbase transaction is the ONLY way new Bitcoin enters
                      supply. Miners write arbitrary data in the coinbase input,
                      but BIP 34 requires the current block height be first. */}
                </div>
              ) : (
                <div className="space-y-1">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="text-xs text-zinc-600">spending</span>
                    {inp.prev_txid && (
                      <Link
                        href={`/explorer/utxo/${inp.prev_txid}/${inp.prev_vout ?? 0}`}
                        className="text-xs font-mono text-orange-400 hover:underline"
                      >
                        {shortHash(inp.prev_txid)}:{inp.prev_vout}
                      </Link>
                    )}
                  </div>
                  <div className="text-xs text-zinc-600">
                    Sequence: 0x{inp.sequence.toString(16).padStart(8, "0")}
                    {inp.sequence === 0xfffffffe && (
                      <span className="ml-2 text-yellow-600">RBF enabled</span>
                    )}
                  </div>
                  {inp.witness.length > 0 && (
                    <div className="text-xs text-zinc-700">
                      Witness: {inp.witness.length} stack item(s)
                    </div>
                  )}
                </div>
              )}
            </div>
          ))}
        </div>
      </div>

      {/* ── Outputs ───────────────────────────────────────────────────────────── */}
      <div>
        <SectionHeader title={`Outputs (${tx.outputs.length})`} />
        <div className="space-y-2">
          {tx.outputs.map((out) => (
            <Link
              key={out.index}
              href={`/explorer/utxo/${tx.txid}/${out.index}`}
              className="flex items-center gap-4 rounded-lg bg-zinc-900 border border-zinc-800 px-4 py-3 hover:border-orange-500/50 transition-colors"
            >
              <span className="text-zinc-600 font-mono text-xs w-6 shrink-0">
                [{out.index}]
              </span>
              <div className="flex-1 min-w-0">
                {out.address ? (
                  <p className="text-xs font-mono text-zinc-300 truncate">
                    {out.address}
                  </p>
                ) : (
                  <p className="text-xs font-mono text-zinc-600">
                    {out.script_type ?? "unknown"}
                  </p>
                )}
              </div>
              <span className="text-sm font-mono text-orange-400 shrink-0">
                {formatBtc(out.value_btc, 8)}
              </span>
            </Link>
          ))}
        </div>
        <p className="text-xs text-zinc-700 mt-2">
          Click an output to check if it&apos;s still unspent (a UTXO).
        </p>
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

function SectionHeader({ title }: { title: string }) {
  return (
    <div className="flex items-center gap-3 mb-3">
      <h2 className="text-sm font-semibold text-zinc-400 uppercase tracking-widest">
        {title}
      </h2>
      <div className="flex-1 h-px bg-zinc-800" />
    </div>
  );
}
