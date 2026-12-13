import { describe, expect, it } from 'vitest';
import { formatBytes, formatPercent, formatRate, formatUptime } from './format';

describe('format', () => {
  it('formats bytes with binary units', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(1024)).toBe('1.0 KB');
    expect(formatBytes(1024 * 1024 * 3)).toBe('3.0 MB');
  });

  it('formats rates per second', () => {
    expect(formatRate(2048)).toBe('2.0 KB/s');
  });

  it('formats percentages without decimals', () => {
    expect(formatPercent(42.6)).toBe('43%');
  });

  it('formats uptime by largest unit', () => {
    expect(formatUptime(90)).toBe('1m');
    expect(formatUptime(3700)).toBe('1h 1m');
    expect(formatUptime(90000)).toBe('1d 1h');
  });
});
