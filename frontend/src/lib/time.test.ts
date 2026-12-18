import { describe, expect, it } from 'vitest';
import { formatRelative, sameDay } from './time';

describe('formatRelative', () => {
  const now = new Date(2026, 11, 18, 12, 0, 0).getTime();
  it('buckets recent times', () => {
    expect(formatRelative(now - 10_000, now)).toBe('just now');
    expect(formatRelative(now - 5 * 60_000, now)).toBe('5 min ago');
    expect(formatRelative(now - 3 * 3_600_000, now)).toBe('3 h ago');
    expect(formatRelative(now - 26 * 3_600_000, now)).toBe('yesterday');
    expect(formatRelative(now - 3 * 86_400_000, now)).toBe('3 days ago');
  });
  it('never reports the future', () => {
    expect(formatRelative(now + 60_000, now)).toBe('just now');
  });
});

describe('sameDay', () => {
  it('compares local calendar days', () => {
    expect(sameDay(new Date(2026, 0, 1, 0, 1).getTime(), new Date(2026, 0, 1, 23, 59).getTime())).toBe(true);
    expect(sameDay(new Date(2026, 0, 1, 23, 59).getTime(), new Date(2026, 0, 2, 0, 1).getTime())).toBe(false);
  });
});
