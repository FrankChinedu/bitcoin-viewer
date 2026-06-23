interface Props {
  label: string;
  value: string;
  sub?: string;
  accent?: boolean;
}

export default function StatCard({ label, value, sub, accent }: Props) {
  return (
    <div className="rounded-xl bg-zinc-900 border border-zinc-800 p-4">
      <p className="text-xs font-medium uppercase tracking-widest text-zinc-500 mb-1">
        {label}
      </p>
      <p
        className={`text-2xl font-bold font-mono leading-tight ${
          accent ? "text-orange-400" : "text-zinc-100"
        }`}
      >
        {value}
      </p>
      {sub && <p className="text-xs text-zinc-500 mt-1">{sub}</p>}
    </div>
  );
}
