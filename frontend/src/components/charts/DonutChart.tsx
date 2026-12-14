import { useState } from 'react';
import { donutSegmentAt, donutSegments } from './chartMath';

interface Slice {
  value: number;
  color: string;
  label: string;
}

interface DonutChartProps {
  slices: Slice[];
  size?: number;
  thickness?: number;
  centerLabel?: string;
  centerValue?: string;
  ariaLabel: string;
  /** Formats a slice value for the hover readout. */
  formatValue?: (value: number) => string;
}

/** Ring chart built from stroked circles (no chart library), with hover readout. */
export function DonutChart({
  slices,
  size = 160,
  thickness = 14,
  centerLabel,
  centerValue,
  ariaLabel,
  formatValue = (value) => String(Math.round(value)),
}: DonutChartProps) {
  const [active, setActive] = useState<number | null>(null);
  const [pointer, setPointer] = useState({ x: 0, y: 0 });
  const radius = (size - thickness) / 2;
  const circumference = 2 * Math.PI * radius;
  const segments = donutSegments(
    slices.map((s) => s.value),
    circumference,
  );
  const total = slices.reduce((sum, s) => sum + Math.max(s.value, 0), 0);
  const activeSlice = active !== null ? slices[active] : undefined;
  const activePercent =
    activeSlice && total > 0 ? (Math.max(activeSlice.value, 0) / total) * 100 : 0;

  const moveTo = (event: React.PointerEvent<HTMLDivElement>) => {
    const rect = event.currentTarget.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const dx = (event.clientX - rect.left) / rect.width - 0.5;
    const dy = (event.clientY - rect.top) / rect.height - 0.5;
    const angle = Math.atan2(dy, dx);
    const fraction = ((angle + Math.PI / 2) / (Math.PI * 2) + 1) % 1;
    setActive(donutSegmentAt(slices.map((s) => s.value), fraction));
    setPointer({ x: event.clientX - rect.left, y: event.clientY - rect.top });
  };

  return (
    <div
      className="relative inline-flex rounded-full outline-none focus-visible:ring-2 focus-visible:ring-accent"
      role="img"
      aria-label={ariaLabel}
      tabIndex={0}
      onPointerMove={moveTo}
      onPointerLeave={() => setActive(null)}
      onBlur={() => setActive(null)}
      onKeyDown={(event) => {
        if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
          event.preventDefault();
          const step = event.key === 'ArrowLeft' ? -1 : 1;
          setActive((current) => {
            const next = (current ?? 0) + step;
            return ((next % slices.length) + slices.length) % slices.length;
          });
          setPointer({ x: size / 2, y: 0 });
        } else if (event.key === 'Escape') {
          setActive(null);
        }
      }}
    >
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`} aria-hidden>
        <circle
          cx={size / 2}
          cy={size / 2}
          r={radius}
          fill="none"
          stroke="var(--surface-2)"
          strokeWidth={thickness}
        />
        {segments.map((segment, index) => (
          <circle
            key={slices[index]?.label ?? index}
            cx={size / 2}
            cy={size / 2}
            r={radius}
            fill="none"
            stroke={slices[index]?.color ?? 'var(--accent)'}
            strokeWidth={active === index ? thickness + 4 : thickness}
            strokeDasharray={`${segment.length} ${circumference - segment.length}`}
            strokeDashoffset={-segment.offset}
            strokeLinecap="butt"
            transform={`rotate(-90 ${size / 2} ${size / 2})`}
            opacity={active === null || active === index ? 1 : 0.35}
            className="transition-[stroke-width,opacity] duration-150"
          />
        ))}
      </svg>
      {(centerValue || centerLabel) && (
        <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center text-center">
          {activeSlice ? (
            <>
              <span
                className="numeric text-base font-semibold"
                style={{ color: activeSlice.color }}
              >
                {activePercent.toFixed(0)}%
              </span>
              <span className="max-w-[80%] truncate text-[10px] text-muted">
                {activeSlice.label}
              </span>
            </>
          ) : (
            <>
              {centerValue && <span className="numeric text-base font-semibold">{centerValue}</span>}
              {centerLabel && <span className="text-[10px] text-muted">{centerLabel}</span>}
            </>
          )}
        </div>
      )}
      {activeSlice && (
        <div
          className="pointer-events-none absolute z-10 -translate-x-1/2 -translate-y-[130%] whitespace-nowrap rounded-lg border border-border bg-[rgb(5_8_7/0.92)] px-2.5 py-1.5 text-[10px] text-muted shadow-lg backdrop-blur"
          style={{ left: pointer.x, top: pointer.y }}
        >
          <span
            className="mr-1.5 inline-block h-1.5 w-1.5 rounded-full align-middle"
            style={{ background: activeSlice.color }}
            aria-hidden
          />
          {activeSlice.label}
          <span className="numeric ml-2 text-text">{formatValue(activeSlice.value)}</span>
        </div>
      )}
    </div>
  );
}
