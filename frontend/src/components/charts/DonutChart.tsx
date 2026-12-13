import { donutSegments } from './chartMath';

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
}

/** Ring chart built from stroked circles (no chart library). */
export function DonutChart({
  slices,
  size = 160,
  thickness = 14,
  centerLabel,
  centerValue,
  ariaLabel,
}: DonutChartProps) {
  const radius = (size - thickness) / 2;
  const circumference = 2 * Math.PI * radius;
  const segments = donutSegments(
    slices.map((s) => s.value),
    circumference,
  );

  return (
    <div className="relative inline-flex" role="img" aria-label={ariaLabel}>
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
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
            strokeWidth={thickness}
            strokeDasharray={`${segment.length} ${circumference - segment.length}`}
            strokeDashoffset={-segment.offset}
            strokeLinecap="butt"
            transform={`rotate(-90 ${size / 2} ${size / 2})`}
          />
        ))}
      </svg>
      {(centerValue || centerLabel) && (
        <div className="absolute inset-0 flex flex-col items-center justify-center text-center">
          {centerValue && <span className="numeric text-xl font-semibold">{centerValue}</span>}
          {centerLabel && <span className="text-xs text-muted">{centerLabel}</span>}
        </div>
      )}
    </div>
  );
}
