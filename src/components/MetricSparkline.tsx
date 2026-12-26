interface SparklineProps {
  values: number[];
  max?: number;
  height?: number;
  color?: string;
}

export function MetricSparkline({ values, max = 100, height = 56, color = "#10b981" }: SparklineProps) {
  const width = 260;
  const safeVals = values.length > 1 ? values : [0, values[0] ?? 0];
  const step = width / (safeVals.length - 1);

  const points = safeVals.map((v, i) => {
    const clamped = Math.max(0, Math.min(max, v));
    const x = i * step;
    const y = height - (clamped / max) * (height - 8) - 4;
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  });

  const linePath = `M ${points.join(" L ")}`;
  const areaPath = `${linePath} L ${width},${height} L 0,${height} Z`;
  const gradId = `sp-${color.replace(/[^a-z0-9]/gi, "")}`;

  return (
    <svg
      viewBox={`0 0 ${width} ${height}`}
      className="w-full overflow-visible"
      style={{ height }}
      preserveAspectRatio="none"
    >
      <defs>
        <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={color} stopOpacity="0.28" />
          <stop offset="100%" stopColor={color} stopOpacity="0" />
        </linearGradient>
      </defs>
      <path d={areaPath} fill={`url(#${gradId})`} />
      <path d={linePath} fill="none" stroke={color} strokeWidth="2" strokeLinejoin="round" strokeLinecap="round" />
    </svg>
  );
}

export function UsageBar({ percent, tone = "emerald" }: { percent: number; tone?: "emerald" | "amber" | "red" }) {
  const clamped = Math.max(0, Math.min(100, percent));
  const color =
    tone === "red" || clamped >= 88
      ? "bg-red-500"
      : tone === "amber" || clamped >= 72
      ? "bg-amber-400"
      : "bg-emerald-500";
  return (
    <div className="h-1.5 w-full overflow-hidden rounded-full bg-obsidian-950">
      <div
        className={`h-full rounded-full transition-all duration-300 ${color}`}
        style={{ width: `${clamped}%` }}
      />
    </div>
  );
}
