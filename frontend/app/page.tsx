// Server component — all data is fetched at render time directly from the backend.
// The only client component is LiveBlock, which handles the WebSocket connection.
import { Suspense } from "react";
import {
  fetchNetwork,
  fetchBlockchain,
  fetchSupply,
  fetchUtxo,
} from "./lib/api";
import {
  formatBtc,
  formatBytes,
  formatDifficulty,
  formatNumber,
  formatTime,
  formatUptime,
  shortHash,
  timeAgo,
} from "./lib/utils";
import StatCard from "./components/StatCard";
import LiveBlock from "./components/LiveBlock";
import ExplorerSearch from "./components/ExplorerSearch";
import Link from "next/link";

// Parallel-fetch all four sections. If one fails the whole page shows an error.
// In production you'd wrap each in its own Suspense boundary.
async function DashboardData() {
  const [network, blockchain, supply, utxo] = await Promise.all([
    fetchNetwork(),
    fetchBlockchain(),
    fetchSupply(),
    fetchUtxo(),
  ]);

  return (
    <>
      {/* ── Network ──────────────────────────────────────────────────────────── */}
      <section id="network" className="scroll-mt-20">
        <SectionHeader title="Network" />
        {/* WHY these stats? They tell you node health at a glance:
            - Connections: is your node talking to peers?
            - Sync: are you on the actual chain tip?
            - Mempool: how busy is the fee market right now? */}
        <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 gap-3">
          <StatCard
            label="Connections"
            value={String(network.connections)}
            sub="active peers"
          />
          <StatCard
            label="Sync"
            value={(network.sync_progress * 100).toFixed(2) + "%"}
            accent={network.sync_progress < 1}
            sub={network.sync_progress >= 1 ? "fully synced" : "catching up"}
          />
          <StatCard
            label="Mempool TXs"
            value={formatNumber(network.mempool_tx_count)}
            sub={formatBytes(network.mempool_bytes)}
          />
          <StatCard
            label="Relay Fee"
            value={network.relay_fee_btc.toFixed(8)}
            sub="BTC/kB minimum"
          />
          <StatCard
            label="Uptime"
            value={formatUptime(network.uptime_secs)}
            sub="node running"
          />
          <StatCard
            label="Node Version"
            value={String(network.version)}
            sub={network.subversion}
          />
        </div>
      </section>

      {/* ── Blockchain ───────────────────────────────────────────────────────── */}
      <section id="blockchain" className="scroll-mt-20 mt-10">
        <SectionHeader title="Blockchain" />
        <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 gap-3 mb-6">
          <StatCard
            label="Block Height"
            value={formatNumber(blockchain.height)}
            accent
            sub={blockchain.chain}
          />
          <StatCard
            label="Difficulty"
            value={formatDifficulty(blockchain.difficulty)}
            sub="current target"
          />
          {/* Next halving countdown — one of the most-watched Bitcoin metrics.
              Every 210,000 blocks the subsidy halves. Historically price rises follow. */}
          <StatCard
            label="Next Halving"
            value={formatNumber(blockchain.halving.blocks_until_next)}
            sub={`blocks · era ${blockchain.halving.halving_number}`}
          />
          <StatCard
            label="Block Reward"
            value={formatBtc(blockchain.halving.current_subsidy_btc, 2)}
            sub="current subsidy"
          />
        </div>

        <h3 className="text-sm font-semibold text-zinc-400 uppercase tracking-widest mb-3">
          Last 5 blocks
        </h3>
        <div className="space-y-2">
          {blockchain.recent_blocks.map((b) => (
            <Link
              key={b.hash}
              href={`/explorer/tx/${b.hash}`}
              className="flex items-center gap-4 rounded-lg bg-zinc-900 border border-zinc-800 px-4 py-3 hover:border-orange-500/50 transition-colors group"
            >
              <span className="text-orange-400 font-mono font-bold text-sm w-16 shrink-0">
                #{formatNumber(b.height)}
              </span>
              <span className="text-zinc-500 font-mono text-xs flex-1 truncate">
                {shortHash(b.hash)}
              </span>
              <span className="text-zinc-400 text-xs shrink-0">
                {b.tx_count} txs
              </span>
              <span className="text-zinc-400 text-xs shrink-0">
                {formatBytes(b.size)}
              </span>
              <span className="text-zinc-600 text-xs shrink-0">
                {timeAgo(b.time)}
              </span>
            </Link>
          ))}
        </div>
        <p className="text-xs text-zinc-600 mt-2">
          Click a block hash to explore it in the transaction viewer.
        </p>
      </section>

      {/* ── UTXO Set ─────────────────────────────────────────────────────────── */}
      <section id="utxo" className="scroll-mt-20 mt-10">
        <SectionHeader title="UTXO Set" />
        {/* The UTXO set is the source of truth for all Bitcoin ownership.
            To validate any payment you only need the UTXO set — not the full chain.
            This is why "unspent transaction outputs" are so fundamental. */}
        {utxo.index_syncing ? (
          <div className="rounded-xl bg-zinc-900 border border-yellow-800/40 p-5">
            <p className="text-yellow-500 text-sm font-mono mb-1">
              coinstatsindex is still building
            </p>
            <p className="text-zinc-500 text-xs">
              UTXO set statistics require the coinstatsindex to finish syncing.
              Check progress:{" "}
              <code className="text-zinc-400">bitcoin-cli getindexinfo</code>.
              The node is currently at block{" "}
              <span className="text-zinc-300">{formatNumber(utxo.height)}</span>.
            </p>
          </div>
        ) : (
          <>
            <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 gap-3">
              <StatCard
                label="Unspent Outputs"
                value={formatNumber(utxo.total_utxos)}
                accent
                sub="UTXOs in existence"
              />
              <StatCard
                label="Total BTC"
                value={formatBtc(utxo.total_btc, 2)}
                sub="in the UTXO set"
              />
              <StatCard
                label="UTXO Set Size"
                value={utxo.utxo_set_size_mb.toFixed(1) + " MB"}
                sub="on disk"
              />
              <StatCard
                label="Transactions"
                value={formatNumber(utxo.transactions)}
                sub="that created UTXOs"
              />
            </div>
            {utxo.from_cache && (
              <p className="text-xs text-zinc-600 mt-3 font-mono">
                Cached snapshot from {formatTime(utxo.snapshot_time)} — refreshes
                every 10 min (gettxoutsetinfo is expensive without coinstatsindex)
              </p>
            )}
          </>
        )}
      </section>

      {/* ── Supply Schedule ──────────────────────────────────────────────────── */}
      <section id="supply" className="scroll-mt-20 mt-10">
        <SectionHeader title="Supply" />
        {/* Bitcoin's fixed supply is enforced in code, not by policy.
            The issuance schedule is deterministic: known exactly, forever.
            21 million = sum of the geometric series: 50 + 25 + 12.5 + … → 0 */}
        {supply.is_estimated && (
          <p className="text-xs text-yellow-600 font-mono mb-3">
            Estimated from subsidy schedule math — coinstatsindex still syncing.
            Actual UTXO sum will be available once the index finishes.
          </p>
        )}
        <div className="grid grid-cols-2 sm:grid-cols-3 gap-3 mb-6">
          <StatCard
            label="Issued"
            value={formatBtc(supply.total_issued_btc, 2)}
            accent
            sub={`${supply.percent_issued.toFixed(4)}% of 21M${supply.is_estimated ? " (est.)" : ""}`}
          />
          <StatCard
            label="Max Supply"
            value="21,000,000 BTC"
            sub="hard cap — in the code"
          />
          <StatCard
            label="Current Era"
            value={`Era ${supply.current_era}`}
            sub={`${formatBtc(supply.current_subsidy_btc, 2)} per block`}
          />
        </div>

        {/* Progress bar showing % issued */}
        <div className="mb-6">
          <div className="flex justify-between text-xs text-zinc-500 mb-1">
            <span>0 BTC</span>
            <span>{supply.percent_issued.toFixed(4)}% issued</span>
            <span>21M BTC</span>
          </div>
          <div className="h-2 w-full rounded-full bg-zinc-800">
            <div
              className="h-2 rounded-full bg-orange-400"
              style={{ width: `${supply.percent_issued}%` }}
            />
          </div>
        </div>

        <h3 className="text-sm font-semibold text-zinc-400 uppercase tracking-widest mb-3">
          Issuance schedule (all 33 eras)
        </h3>
        <div className="overflow-x-auto">
          <table className="w-full text-xs font-mono text-left border-collapse">
            <thead>
              <tr className="text-zinc-600 border-b border-zinc-800">
                <th className="py-2 pr-4">Era</th>
                <th className="py-2 pr-4">Block range</th>
                <th className="py-2 pr-4">Subsidy</th>
                <th className="py-2 pr-4">Era total</th>
                <th className="py-2">Status</th>
              </tr>
            </thead>
            <tbody>
              {supply.eras.map((era) => (
                <tr
                  key={era.era}
                  className={`border-b border-zinc-900 ${
                    era.era === supply.current_era
                      ? "text-orange-400"
                      : era.already_mined
                      ? "text-zinc-600"
                      : "text-zinc-400"
                  }`}
                >
                  <td className="py-1.5 pr-4">{era.era}</td>
                  <td className="py-1.5 pr-4">
                    {formatNumber(era.start_height)}–{formatNumber(era.end_height)}
                  </td>
                  <td className="py-1.5 pr-4">
                    {era.subsidy_btc.toFixed(8)} BTC
                  </td>
                  <td className="py-1.5 pr-4">
                    {era.total_btc.toFixed(2)} BTC
                  </td>
                  <td className="py-1.5">
                    {era.already_mined
                      ? "mined"
                      : era.era === supply.current_era
                      ? "← current"
                      : "future"}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="text-xs text-zinc-600 mt-3">
          After era 32 the subsidy rounds to 0 satoshis. From that point miners
          earn fees only — the supply is truly fixed.
        </p>
      </section>

      {/* ── Explorer ─────────────────────────────────────────────────────────── */}
      <section id="explorer" className="scroll-mt-20 mt-10">
        <SectionHeader title="Explorer" />
        <p className="text-sm text-zinc-500 mb-4">
          Search any block hash, transaction ID, block height, or{" "}
          <span className="font-mono text-zinc-400">txid:vout</span> to inspect
          a specific UTXO.
        </p>
        <ExplorerSearch />
      </section>
    </>
  );
}

export default function Home() {
  return (
    <div className="space-y-2">
      {/* Top bar: live WebSocket block indicator */}
      <div className="flex items-center justify-between mb-6">
        <div>
          <h1 className="text-2xl font-bold text-zinc-100">
            Bitcoin Node Dashboard
          </h1>
          <p className="text-sm text-zinc-500 mt-0.5">
            Live data from your local full node
          </p>
        </div>
        <LiveBlock />
      </div>

      <Suspense fallback={<LoadingState />}>
        <DashboardData />
      </Suspense>
    </div>
  );
}

function SectionHeader({ title }: { title: string }) {
  return (
    <div className="flex items-center gap-3 mb-4">
      <h2 className="text-lg font-bold text-zinc-100">{title}</h2>
      <div className="flex-1 h-px bg-zinc-800" />
    </div>
  );
}

function LoadingState() {
  return (
    <div className="flex items-center justify-center py-32 text-zinc-600 font-mono text-sm">
      Fetching from node…
    </div>
  );
}
