import { useId, useState } from 'react';
import { areaPath, linePath, nearestIndex, scaleY } from './chartMath';

interface Series {
  values: number[];
  color: string;
  label: string;
}

interface LineChartProps {
  series: Series[];
  height?: number;
  max?: number;
  ariaLabel: string;
  /** Formats a value for the hover readout, e.g. `42%` or `1.2 MB/s`. */
  formatValue?: (value: number) => string;
}

/** Horizontal position of the hover tooltip, clamped to the chart edges. */
function tooltipStyle(fraction: number): React.CSSProperties {
  if (fraction < 0.18) return { left: '0%' };
  if (fraction > 0.82) return { right: '0%' };
  return { left: `${fraction * 100}%`, transform: 'translateX(-50%)' };
}

/**
 * Lightweight multi-series SVG line chart with area gradients and a hover
 * readout: crosshair, per-series dots and a tooltip with the exact values.
 */
export function LineChart({
  series,
  height = 160,
  max = 100,
  ariaLabel,
  formatValue = (value) => value.toFixed(0),
}: LineChartProps) {
  const gradientId = useId();
  const width = 600;
  const [active, setActive] = useState<number | null>(null);
  const count = Math.max(0, ...series.map((s) => s.values.length));
  const fraction = active === null || count <= 1 ? null : active / (count - 1);

  const moveTo = (clientX: number, element: HTMLElement) => {
    const rect = element.getBoundingClientRect();
    if (rect.width <= 0 || count === 0) return;
    setActive(nearestIndex((clientX - rect.left) / rect.width, count));
  };

  return (
    <div
      className="relative h-full w-full rounded-md outline-none focus-visible:ring-2 focus-visible:ring-accent"
      tabIndex={0}
      role="img"
      aria-label={ariaLabel}
      onPointerMove={(event) => moveTo(event.clientX, event.currentTarget)}
      onPointerLeave={() => setActive(null)}
      onBlur={() => setActive(null)}
      onKeyDown={(event) => {
        if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
          event.preventDefault();
          const step = event.key === 'ArrowLeft' ? -1 : 1;
          setActive((current) => {
            const base = current ?? count - 1;
            return Math.min(Math.max(base + step, 0), count - 1);
          });
        } else if (event.key === 'Escape') {
          setActive(null);
        }
      }}
    >
      <svg
        viewBox={`0 0 ${width} ${height}`}
        preserveAspectRatio="none"
        className="h-full w-full"
        aria-hidden
      >
        <defs>
          {series.map((s, i) => (
            <linearGradient key={s.label} id={`${gradientId}-${i}`} x1="0" x2="0" y1="0" y2="1">
              <stop offset="0%" stopColor={s.color} stopOpacity="0.35" />
              <stop offset="100%" stopColor={s.color} stopOpacity="0" />
            </linearGradient>
          ))}
        </defs>
        {[0.25, 0.5, 0.75].map((gridFraction) => (
          <line
            key={gridFraction}
            x1={0}
            x2={width}
            y1={height * gridFraction}
            y2={height * gridFraction}
            stroke="var(--border)"
            strokeDasharray="4 6"
          />
        ))}
        {series.map((s, i) => (
          <g key={s.label}>
            <path d={areaPath(s.values, width, height, max)} fill={`url(#${gradientId}-${i})`} />
            <path
              d={linePath(s.values, width, height, max)}
              fill="none"
              stroke={s.color}
              strokeWidth={2}
              strokeLinejoin="round"
              strokeLinecap="round"
              vectorEffect="non-scaling-stroke"
            />
          </g>
        ))}
      </svg>

      {fraction !== null && active !== null && (
        <>
          <div
            className="pointer-events-none absolute inset-y-0 w-px bg-[var(--border-strong)]"
            style={{ left: `${fraction * 100}%` }}
            aria-hidden
          />
          {series.map((s) => {
            if (s.values.length === 0) return null;
            const index = Math.min(active, s.values.length - 1);
            const x = s.values.length <= 1 ? 0 : index / (s.values.length - 1);
            const y = scaleY(s.values[index] ?? 0, max, 1);
            return (
              <span
                key={s.label}
                aria-hidden
                className="pointer-events-none absolute h-1.5 w-1.5 -translate-x-1/2 -translate-y-1/2 rounded-full"
                style={{ left: `${x * 100}%`, top: `${y * 100}%`, background: s.color }}
              />
            );
          })}
          <div
            className="pointer-events-none absolute top-2 z-10 min-w-24 rounded-lg border border-border bg-[rgb(5_8_7/0.92)] px-2.5 py-1.5 text-[11px] text-muted shadow-lg backdrop-blur"
            style={tooltipStyle(fraction)}
          >
            {series.map((s) => {
              const index = Math.min(active, Math.max(s.values.length - 1, 0));
              const value = s.values.length > 0 ? (s.values[index] ?? 0) : 0;
              return (
                <div key={s.label} className="flex items-center justify-between gap-3">
                  <span className="flex items-center gap-1.5">
                    <span
                      className="h-1.5 w-1.5 rounded-full"
                      style={{ background: s.color }}
                      aria-hidden
                    />
                    {s.label}
                  </span>
                  <span className="numeric text-text">{formatValue(value)}</span>
                </div>
              );
            })}
          </div>
        </>
      )}
    </div>
  );
}
