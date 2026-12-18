import { useId } from 'react';
import { areaPath, linePath } from '../charts/chartMath';

/**
 * Compact area chart for tiles (network, CPU history). Pure SVG, scales to
 * its container width via viewBox.
 */
export function Sparkline({
  values,
  max,
  height = 56,
  color = 'var(--accent)',
  label,
}: {
  values: number[];
  /** Upper bound; defaults to the series max (min 1). */
  max?: number;
  height?: number;
  color?: string;
  label: string;
}) {
  const id = useId();
  const width = 240;
  const top = max ?? Math.max(1, ...values);
  if (values.length < 2) {
    return <div style={{ height }} aria-label={label} role="img" />;
  }
  return (
    <svg viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none" className="block w-full" style={{ height }} role="img" aria-label={label}>
      <defs>
        <linearGradient id={`spark-${id}`} x1="0" x2="0" y1="0" y2="1">
          <stop offset="0%" stopColor={color} stopOpacity={0.35} />
          <stop offset="100%" stopColor={color} stopOpacity={0} />
        </linearGradient>
      </defs>
      <path d={areaPath(values, width, height, top)} fill={`url(#spark-${id})`} />
      <path d={linePath(values, width, height, top)} fill="none" stroke={color} strokeWidth={1.75} vectorEffect="non-scaling-stroke" strokeLinejoin="round" />
    </svg>
  );
}
