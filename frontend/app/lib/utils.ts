// Formatting utilities used across dashboard components.

export function formatBtc(btc: number, decimals = 8): string {
  return btc.toFixed(decimals) + " BTC";
}

export function formatSats(sats: number): string {
  return sats.toLocaleString() + " sats";
}

export function formatNumber(n: number): string {
  return n.toLocaleString();
}

export function formatBytes(bytes: number): string {
  if (bytes >= 1_000_000) return (bytes / 1_000_000).toFixed(2) + " MB";
  if (bytes >= 1_000) return (bytes / 1_000).toFixed(1) + " KB";
  return bytes + " B";
}

// Unix timestamp → "YYYY-MM-DD HH:MM UTC"
export function formatTime(unix: number): string {
  return new Date(unix * 1000).toUTCString().replace(" GMT", " UTC");
}

// How long ago in human-readable form
export function timeAgo(unix: number): string {
  const secs = Math.floor(Date.now() / 1000) - unix;
  if (secs < 60) return `${secs}s ago`;
  if (secs < 3600) return `${Math.floor(secs / 60)}m ago`;
  if (secs < 86400) return `${Math.floor(secs / 3600)}h ago`;
  return `${Math.floor(secs / 86400)}d ago`;
}

export function formatDifficulty(d: number): string {
  const t = d / 1e12;
  return t.toFixed(2) + "T";
}

// Truncate a txid/hash for display: first 8 + "…" + last 8
export function shortHash(hash: string): string {
  if (hash.length <= 20) return hash;
  return hash.slice(0, 8) + "…" + hash.slice(-8);
}

export function formatUptime(secs: number): string {
  const days = Math.floor(secs / 86400);
  const hours = Math.floor((secs % 86400) / 3600);
  const mins = Math.floor((secs % 3600) / 60);
  if (days > 0) return `${days}d ${hours}h`;
  if (hours > 0) return `${hours}h ${mins}m`;
  return `${mins}m`;
}
