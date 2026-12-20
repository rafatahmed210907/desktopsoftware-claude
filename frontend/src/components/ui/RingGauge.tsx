import { motion } from 'motion/react';
import type { ReactNode } from 'react';
import { springSoft } from '../../lib/motion';

import { TONE_COLOR, toneForPercent } from './tone';
import type { Tone } from './tone';

/** Fraction of the ring that is drawn; the gap sits at the bottom. */
const SWEEP = 0.78;

/**
 * Open ring gauge (like a speedometer) with the value in the middle.
 * `value` is 0-100; null renders an empty track with a dash.
 */
export function RingGauge({
  value,
  size = 92,
  stroke = 8,
  tone,
  label,
  children,
}: {
  value: number | null;
  size?: number;
  stroke?: number;
  tone?: Tone;
  /** Accessible description, e.g. "CPU usage". */
  label: string;
  /** Center content; defaults to the rounded percentage. */
  children?: ReactNode;
}) {
  const radius = (size - stroke) / 2;
  const circumference = 2 * Math.PI * radius;
  const arc = circumference * SWEEP;
  const clamped = value === null ? 0 : Math.min(100, Math.max(0, value));
  const color = TONE_COLOR[tone ?? toneForPercent(clamped)];
  // Rotate so the gap is centered at the bottom.
  const rotation = 90 + ((1 - SWEEP) / 2) * 360;
  return (
    <div
      className="relative grid shrink-0 place-items-center"
      style={{ width: size, height: size }}
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={value === null ? undefined : Math.round(clamped)}
    >
      {/* overflow visible: the arc's glow reaches past the box and would be cut off at the ends. */}
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`} style={{ transform: `rotate(${rotation}deg)`, overflow: 'visible' }} aria-hidden>
        <circle
          cx={size / 2}
          cy={size / 2}
          r={radius}
          fill="none"
          stroke="var(--track)"
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={`${arc} ${circumference}`}
        />
        <motion.circle
          cx={size / 2}
          cy={size / 2}
          r={radius}
          fill="none"
          stroke={color}
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={`${arc} ${circumference}`}
          initial={{ strokeDashoffset: arc }}
          animate={{ strokeDashoffset: arc * (1 - clamped / 100) }}
          transition={springSoft}
          style={{ filter: `drop-shadow(0 0 6px ${color})` }}
        />
      </svg>
      <div className="absolute inset-0 grid place-items-center text-center">
        {children ?? (
          <span className="tabular font-display text-[20px] font-semibold tracking-tight text-text">
            {value === null ? '–' : `${Math.round(clamped)}%`}
          </span>
        )}
      </div>
    </div>
  );
}
