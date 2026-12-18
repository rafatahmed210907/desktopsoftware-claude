/** Semantic tones shared by gauges, bars, dots and badges. */
export type Tone = 'accent' | 'good' | 'warn' | 'bad';

export const TONE_COLOR: Record<Tone, string> = {
  accent: 'var(--accent)',
  good: 'var(--good)',
  warn: 'var(--warn)',
  bad: 'var(--bad)',
};

/** Default tone for a usage percentage: calm until it gets busy. */
export function toneForPercent(percent: number): Tone {
  if (percent >= 90) return 'bad';
  if (percent >= 75) return 'warn';
  return 'accent';
}
