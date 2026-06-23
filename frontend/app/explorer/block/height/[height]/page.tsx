// Redirect /explorer/block/height/:height → /explorer/block/:hash
// The backend has no height-to-hash endpoint at the block detail level,
// so we do a quick API call to resolve the hash then hand off.
import { redirect } from "next/navigation";

const BASE = process.env.NEXT_PUBLIC_API_URL ?? "http://localhost:8000";

export default async function HeightRedirect({
  params,
}: {
  params: Promise<{ height: string }>;
}) {
  const { height } = await params;

  // Fetch recent blocks and find the matching height, or use blockchain info
  // to get the hash at this height via a workaround: fetch blockchain to get tip,
  // then the explorer search goes to the hash page.
  // Simplest approach: just show a page that links to the tx explorer.
  try {
    const res = await fetch(`${BASE}/api/blockchain`, {
      next: { revalidate: 0 },
    });
    const data = (await res.json()) as { recent_blocks: { height: number; hash: string }[] };
    const found = data.recent_blocks.find(
      (b) => b.height === parseInt(height, 10)
    );
    if (found) redirect(`/explorer/block/${found.hash}`);
  } catch {
    // fall through to error display
  }

  return (
    <div className="py-16 text-center">
      <p className="text-zinc-400 font-mono">
        Block #{height} not in recent cache.
      </p>
      <p className="text-zinc-600 text-sm mt-2">
        Paste the block hash directly to look it up.
      </p>
    </div>
  );
}
