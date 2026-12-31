import { decimal } from '../lang/say';
// Formatting helpers shared by dashboard panels.

/** Formats a byte count using binary units (KiB, MiB, ...). */
export function formatBytes(bytes: number, unit: 'bytes' | 'bits' = 'bytes'): string {
  const value = unit === 'bits' ? bytes * 8 : bytes;
  const suffix = unit === 'bits' ? 'b' : 'B';
  const units = ['', 'K', 'M', 'G', 'T'];
  let scaled = Math.max(value, 0);
  let index = 0;
  while (scaled >= 1024 && index < units.length - 1) {
    scaled /= 1024;
    index += 1;
  }
  const decimals = scaled >= 100 || index === 0 ? 0 : 1;
  return `${decimal(scaled, decimals)} ${units[index]}${suffix}`;
}

/** Formats a per-second rate. */
export function formatRate(bytesPerSec: number, unit: 'bytes' | 'bits' = 'bytes'): string {
  return `${formatBytes(bytesPerSec, unit)}/s`;
}

/** Formats megabytes as a human size. */
export function formatMb(mb: number): string {
  return formatBytes(mb * 1024 * 1024);
}

/** Formats a 0-100 percentage. */
export function formatPercent(value: number): string {
  return `${value.toFixed(0)}%`;
}

/** Formats seconds as d h m. */
export function formatUptime(seconds: number): string {
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (days > 0) return `${days}d ${hours}h`;
  if (hours > 0) return `${hours}h ${minutes}m`;
  return `${minutes}m`;
}
