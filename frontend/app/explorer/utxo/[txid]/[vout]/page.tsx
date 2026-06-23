import { fetchUtxoDetail } from "@/app/lib/api";
import { formatBtc, formatNumber, shortHash } from "@/app/lib/utils";
import Link from "next/link";

export default async function UtxoPage({
  params,
}: {
  params: Promise<{ txid: string; vout: string }>;
}) {
  const { txid, vout } = await params;
  const voutNum = parseInt(vout, 10);

  let utxo;
  try {
    utxo = await fetchUtxoDetail(txid, voutNum);
  } catch {
    return (
      <div className="py-16 text-center">
        <p className="text-red-400 font-mono text-sm">
          Error fetching UTXO {shortHash(txid)}:{vout}
        </p>
        <Link href="/" className="text-orange-400 text-sm mt-4 inline-block">
          ← Dashboard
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
        <Link
          href={`/explorer/tx/${txid}`}
          className="text-orange-400 text-sm hover:underline"
        >
          TX ↗
        </Link>
        <span className="text-zinc-700">/</span>
        <span className="text-zinc-400 text-sm font-mono">
          output [{vout}]
        </span>
      </div>

      <div
        className={`rounded-xl border p-6 ${
          utxo.is_unspent
            ? "bg-zinc-900 border-green-800/50"
            : "bg-zinc-900 border-red-900/50"
        }`}
      >
        <div className="flex items-center gap-3 mb-3">
          <h1 className="text-lg font-bold text-zinc-100">UTXO</h1>
          <span
            className={`text-xs font-mono px-2 py-0.5 rounded ${
              utxo.is_unspent
                ? "bg-green-900/40 text-green-400"
                : "bg-red-900/40 text-red-400"
            }`}
          >
            {utxo.is_unspent ? "UNSPENT" : "SPENT"}
          </span>
          {utxo.coinbase && (
            <span className="text-xs font-mono bg-orange-900/40 text-orange-400 px-2 py-0.5 rounded">
              coinbase
            </span>
          )}
        </div>

        {/* An "unspent transaction output" is the unit of Bitcoin ownership.
            Your wallet balance is literally the sum of UTXOs whose locking
            scripts (addresses) you can satisfy with your private key. */}
        <p className="text-xs font-mono text-zinc-500 break-all">
          {txid}:{vout}
        </p>
      </div>

      {utxo.is_unspent ? (
        <div className="grid grid-cols-2 sm:grid-cols-3 gap-3">
          <div className="rounded-lg bg-zinc-900 border border-zinc-800 p-4 col-span-2 sm:col-span-1">
            <p className="text-xs text-zinc-600 uppercase tracking-widest mb-1">
              Value
            </p>
            <p className="text-2xl font-bold font-mono text-orange-400">
              {formatBtc(utxo.value_btc)}
            </p>
            <p className="text-xs text-zinc-600 mt-1">
              {formatNumber(utxo.value_satoshis)} satoshis
            </p>
          </div>
          <Field
            label="Confirmations"
            value={formatNumber(utxo.confirmations)}
            sub={
              utxo.confirmations > 6
                ? "fully confirmed"
                : utxo.confirmations === 0
                ? "unconfirmed"
                : "confirming…"
            }
          />
          {utxo.script_type && (
            <Field label="Script type" value={utxo.script_type} />
          )}
          {utxo.address && (
            <div className="rounded-lg bg-zinc-900 border border-zinc-800 p-3 col-span-2 sm:col-span-3">
              <p className="text-xs text-zinc-600 uppercase tracking-widest mb-1">
                Address
              </p>
              {/* The address encodes the locking script in human-readable form.
                  bc1q... = P2WPKH (SegWit v0 key hash)
                  bc1p... = P2TR  (Taproot / SegWit v1)
                  1...    = P2PKH (legacy)
                  3...    = P2SH  (script hash, often multisig) */}
              <p className="text-sm font-mono text-zinc-100 break-all">
                {utxo.address}
              </p>
            </div>
          )}
          {utxo.coinbase && (
            <div className="col-span-2 sm:col-span-3 rounded-lg bg-orange-900/20 border border-orange-900/40 p-3">
              <p className="text-xs text-orange-400">
                Coinbase UTXO — must wait 100 confirmations before spending
                (maturity rule). Protects against spending a block reward from
                an orphaned block.
              </p>
            </div>
          )}
        </div>
      ) : (
        <div className="rounded-lg bg-zinc-900 border border-zinc-800 p-6 text-center">
          <p className="text-zinc-400 text-sm">
            This output has been spent and no longer exists in the UTXO set.
          </p>
          <p className="text-zinc-600 text-xs mt-2">
            To find which transaction spent it you would need to search the full
            spending index (not available in the default Bitcoin Core API).
          </p>
        </div>
      )}
    </div>
  );
}

function Field({
  label,
  value,
  sub,
}: {
  label: string;
  value: string;
  sub?: string;
}) {
  return (
    <div className="rounded-lg bg-zinc-900 border border-zinc-800 p-3">
      <p className="text-xs text-zinc-600 uppercase tracking-widest mb-1">
        {label}
      </p>
      <p className="text-sm font-mono text-zinc-100">{value}</p>
      {sub && <p className="text-xs text-zinc-600 mt-1">{sub}</p>}
    </div>
  );
}
