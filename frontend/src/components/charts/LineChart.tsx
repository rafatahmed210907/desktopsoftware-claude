import { useId } from 'react';
import { areaPath, linePath } from './chartMath';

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
}

/** Lightweight multi-series SVG line chart with area gradients. */
export function LineChart({ series, height = 160, max = 100, ariaLabel }: LineChartProps) {
  const gradientId = useId();
  const width = 600;

  return (
    <svg
      role="img"
      aria-label={ariaLabel}
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="none"
      className="h-full w-full"
    >
      <defs>
        {series.map((s, i) => (
          <linearGradient key={s.label} id={`${gradientId}-${i}`} x1="0" x2="0" y1="0" y2="1">
            <stop offset="0%" stopColor={s.color} stopOpacity="0.35" />
            <stop offset="100%" stopColor={s.color} stopOpacity="0" />
          </linearGradient>
        ))}
      </defs>
      {[0.25, 0.5, 0.75].map((fraction) => (
        <line
          key={fraction}
          x1={0}
          x2={width}
          y1={height * fraction}
          y2={height * fraction}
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
  );
}
