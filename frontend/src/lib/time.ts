/** "just now", "5 min ago", "3 h ago", "yesterday", then a short date. */
import { locale } from '../lang/say';
export function formatRelative(atMs: number, nowMs: number = Date.now()): string {
  const seconds = Math.max(0, Math.round((nowMs - atMs) / 1000));
  if (seconds < 45) return 'just now';
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  const days = Math.round(hours / 24);
  if (days === 1) return 'yesterday';
  if (days < 7) return `${days} days ago`;
  return new Date(atMs).toLocaleDateString(locale(), { month: 'short', day: 'numeric' });
}

/** Whether two timestamps fall on the same local calendar day. */
export function sameDay(a: number, b: number): boolean {
  const x = new Date(a);
  const y = new Date(b);
  return x.getFullYear() === y.getFullYear() && x.getMonth() === y.getMonth() && x.getDate() === y.getDate();
}

/** How much time a chart covers: "minute", "90 seconds", "7.5 minutes" (after "last"). */
export function formatSpan(ms: number): string {
  const seconds = Math.round(ms / 1000);
  if (seconds === 60) return 'minute';
  if (seconds < 120) return `${seconds} seconds`;
  return `${Number((seconds / 60).toFixed(1))} minutes`;
}
