import { motion, useReducedMotion } from 'motion/react';
import { Search } from 'lucide-react';
import { springSoft } from '../../lib/motion';

const SIZE = 236;
const TICKS = 72;

type RingState = 'idle' | 'scanning' | 'done-clean' | 'done-issues';

/**
 * Driver Booster's hero control: a ringed button. Idle it invites a scan,
 * scanning it shows progress with a sweeping arc and turns into Stop, and
 * after a scan it shows the result in the accent (clean) or warn color.
 */
export function ScanRing({
  state,
  percent,
  issues,
  onScan,
  onStop,
}: {
  state: RingState;
  percent: number | null;
  issues: number;
  onScan: () => void;
  onStop: () => void;
}) {
  const reduce = useReducedMotion();
  const scanning = state === 'scanning';
  const color = state === 'done-issues' ? 'var(--warn)' : 'var(--accent)';
  const radius = 92;
  const circumference = 2 * Math.PI * radius;
  const progress = scanning ? (percent ?? 8) / 100 : state === 'idle' ? 0 : 1;

  let label = 'Scan';
  if (scanning) label = 'Stop';
  else if (state === 'done-issues') label = String(issues);
  else if (state === 'done-clean') label = 'Rescan';

  return (
    <div className="relative grid place-items-center" style={{ width: SIZE, height: SIZE }}>
      {/* Soft glow that breathes while scanning. */}
      <motion.div
        aria-hidden
        className="absolute inset-6 rounded-full"
        style={{ background: `radial-gradient(circle, color-mix(in srgb, ${color} 28%, transparent), transparent 70%)` }}
        animate={scanning && !reduce ? { scale: [1, 1.08, 1], opacity: [0.7, 1, 0.7] } : { scale: 1, opacity: 0.6 }}
        transition={scanning ? { duration: 2.4, repeat: Infinity, ease: 'easeInOut' } : springSoft}
      />
      <svg viewBox={`0 0 ${SIZE} ${SIZE}`} className="absolute inset-0" aria-hidden>
        {/* Tick ring */}
        {Array.from({ length: TICKS }, (_, index) => {
          const angle = (index / TICKS) * Math.PI * 2;
          const lit = index / TICKS < progress;
          const inner = 104;
          const outer = index % 6 === 0 ? 114 : 110;
          return (
            <line
              key={index}
              x1={SIZE / 2 + Math.sin(angle) * inner}
              y1={SIZE / 2 - Math.cos(angle) * inner}
              x2={SIZE / 2 + Math.sin(angle) * outer}
              y2={SIZE / 2 - Math.cos(angle) * outer}
              stroke={lit ? color : 'var(--border-strong)'}
              strokeWidth={index % 6 === 0 ? 2 : 1.2}
              strokeLinecap="round"
              style={{ transition: 'stroke 0.3s ease' }}
            />
          );
        })}
        {/* Track */}
        <circle cx={SIZE / 2} cy={SIZE / 2} r={radius} fill="none" stroke="var(--track)" strokeWidth={10} />
        {/* Progress arc */}
        <motion.circle
          cx={SIZE / 2}
          cy={SIZE / 2}
          r={radius}
          fill="none"
          stroke={color}
          strokeWidth={10}
          strokeLinecap="round"
          transform={`rotate(-90 ${SIZE / 2} ${SIZE / 2})`}
          strokeDasharray={circumference}
          initial={false}
          animate={{ strokeDashoffset: circumference * (1 - progress) }}
          transition={springSoft}
          style={{ filter: `drop-shadow(0 0 6px ${color})` }}
        />
      </svg>
      {/* Sweeping arc while scanning */}
      {scanning && !reduce && (
        <motion.svg
          viewBox={`0 0 ${SIZE} ${SIZE}`}
          className="absolute inset-0"
          aria-hidden
          animate={{ rotate: 360 }}
          transition={{ duration: 1.6, repeat: Infinity, ease: 'linear' }}
        >
          <circle
            cx={SIZE / 2}
            cy={SIZE / 2}
            r={78}
            fill="none"
            stroke={color}
            strokeOpacity={0.55}
            strokeWidth={3}
            strokeLinecap="round"
            strokeDasharray={`${2 * Math.PI * 78 * 0.18} ${2 * Math.PI * 78}`}
          />
        </motion.svg>
      )}
      <motion.button
        type="button"
        onClick={scanning ? onStop : onScan}
        whileHover={{ scale: 1.04 }}
        whileTap={{ scale: 0.96 }}
        className="relative z-10 grid h-[132px] w-[132px] place-items-center rounded-full text-text outline-none focus-visible:ring-2 focus-visible:ring-accent"
        style={{ background: 'var(--surface-2)', border: '1px solid var(--glass-border)', boxShadow: 'var(--elev-2)' }}
        aria-label={scanning ? 'Stop scan' : state === 'idle' ? 'Scan drivers' : 'Scan again'}
      >
        <span className="flex flex-col items-center gap-1">
          {state === 'idle' ? (
            <Search size={34} strokeWidth={2.2} className="text-accent" aria-hidden />
          ) : (
            <span className="tabular text-[30px] font-semibold leading-none" style={{ color: state === 'done-issues' ? 'var(--warn)' : undefined }}>
              {label}
            </span>
          )}
          <span className="text-[11px] font-medium uppercase tracking-[0.16em] text-muted">
            {scanning ? `${Math.round(percent ?? 0)}%` : state === 'idle' ? 'Scan' : state === 'done-issues' ? 'to fix' : 'all good'}
          </span>
        </span>
      </motion.button>
    </div>
  );
}
