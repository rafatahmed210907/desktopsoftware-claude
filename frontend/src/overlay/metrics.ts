import { locale } from '../lang/say';
import { formatRate } from '../lib/format';
import type { Metric, SystemSnapshot } from '../types/metrics';

export type MetricGroup = 'FPS' | 'GPU' | 'CPU' | 'Memory' | 'Storage' | 'Network' | 'System';

export interface OverlayMetric {
  id: string;
  group: MetricGroup;
  /** Settings label, e.g. "GPU Temperature". */
  label: string;
  /** HUD label, e.g. "GPU TEMP". */
  short: string;
  /** The live value, or null when this PC can't report it ("N/A"). */
  read: (snapshot: SystemSnapshot) => string | null;
  /** Why there is no value right now, shown under the option. */
  reason?: (snapshot: SystemSnapshot) => string | null;
}

const num = (metric: Metric<number> | undefined) => (metric?.state === 'available' ? metric.value : null);
const why = (metric: Metric<number> | undefined) => (metric?.state === 'unavailable' ? metric.reason : null);
const fmt = (value: number | null, unit: string, digits = 0) => (value === null ? null : `${value.toFixed(digits)} ${unit}`);
const gb = (mb: number) => `${(mb / 1024).toFixed(1)} GB`;

/** Drops vendor boilerplate: "NVIDIA GeForce RTX 2060 SUPER" -> "RTX 2060 SUPER". */
export function shortName(name: string): string {
  return name
    .replace(/\(R\)|\(TM\)|®|™/gi, '')
    .replace(/^(NVIDIA GeForce|NVIDIA|AMD Radeon|AMD|Intel\(R\)|Intel)\s+/i, '')
    .replace(/\s+\d+-Core Processor$/i, '')
    .replace(/\s+CPU @.*$/i, '')
    .replace(/\s+/g, ' ')
    .trim();
}

/** Every metric the HUD offers, in display order (matches METRICS in overlay.rs). */
export const OVERLAY_METRICS: OverlayMetric[] = [
  {
    id: 'fps', group: 'FPS', label: 'Frame rate', short: 'FPS',
    read: (s) => {
      const fps = num(s.frameRate);
      return fps === null ? null : fps.toFixed(0);
    },
    reason: (s) => why(s.frameRate),
  },
  { id: 'gpuName', group: 'GPU', label: 'GPU name', short: 'GPU', read: (s) => shortName(s.gpu.name) || null },
  { id: 'gpuUtil', group: 'GPU', label: 'GPU utilization', short: 'GPU UTIL', read: (s) => fmt(num(s.gpu.usagePercent), '%') },
  { id: 'gpuTemp', group: 'GPU', label: 'GPU temperature', short: 'GPU TEMP', read: (s) => fmt(num(s.gpu.temperatureC), '°C') },
  { id: 'gpuClock', group: 'GPU', label: 'GPU clock', short: 'GPU CLK', read: (s) => fmt(num(s.gpu.coreClockMhz), 'MHz') },
  { id: 'gpuPower', group: 'GPU', label: 'GPU power', short: 'GPU PWR', read: (s) => fmt(num(s.gpu.powerWatts), 'W', 1) },
  { id: 'gpuFan', group: 'GPU', label: 'GPU fan speed', short: 'GPU FAN', read: (s) => fmt(num(s.gpu.fanPercent), '%') },
  {
    id: 'vramUsed', group: 'GPU', label: 'Video memory used', short: 'VRAM',
    read: (s) => {
      const used = num(s.gpu.memoryUsedMb);
      return used === null ? null : gb(used);
    },
  },
  { id: 'vramClock', group: 'GPU', label: 'Video memory clock', short: 'VRAM CLK', read: (s) => fmt(num(s.gpu.memoryClockMhz), 'MHz') },
  { id: 'cpuName', group: 'CPU', label: 'CPU name', short: 'CPU', read: (s) => shortName(s.cpu.name) || null },
  { id: 'cpuUtil', group: 'CPU', label: 'CPU utilization', short: 'CPU UTIL', read: (s) => fmt(s.cpu.usagePercent, '%') },
  { id: 'cpuTemp', group: 'CPU', label: 'CPU temperature', short: 'CPU TEMP', read: (s) => fmt(num(s.cpu.temperatureC), '°C'), reason: (s) => why(s.cpu.temperatureC) },
  { id: 'cpuClock', group: 'CPU', label: 'CPU clock', short: 'CPU CLK', read: (s) => fmt(num(s.cpu.clockMhz), 'MHz') },
  { id: 'ramUsed', group: 'Memory', label: 'RAM used', short: 'RAM', read: (s) => gb(s.memory.usedMb) },
  { id: 'ramPercent', group: 'Memory', label: 'RAM usage', short: 'RAM %', read: (s) => fmt(s.memory.usagePercent, '%') },
  { id: 'diskRead', group: 'Storage', label: 'Disk read', short: 'DISK R', read: (s) => formatRate(s.disk?.readBytesPerSec ?? 0) },
  { id: 'diskWrite', group: 'Storage', label: 'Disk write', short: 'DISK W', read: (s) => formatRate(s.disk?.writeBytesPerSec ?? 0) },
  { id: 'netDown', group: 'Network', label: 'Download', short: 'NET ↓', read: (s) => formatRate(s.network.rxBytesPerSec) },
  { id: 'netUp', group: 'Network', label: 'Upload', short: 'NET ↑', read: (s) => formatRate(s.network.txBytesPerSec) },
  {
    id: 'time', group: 'System', label: 'Clock', short: 'TIME',
    read: () => new Date().toLocaleTimeString(locale(), { hour: '2-digit', minute: '2-digit' }),
  },
];

export const METRIC_GROUPS: MetricGroup[] = ['FPS', 'GPU', 'CPU', 'Memory', 'Storage', 'Network', 'System'];

/** Short group label for the linear and double layouts. */
export const GROUP_SHORT: Record<MetricGroup, string> = {
  FPS: 'FPS', GPU: 'GPU', CPU: 'CPU', Memory: 'RAM', Storage: 'DISK', Network: 'NET', System: '',
};

/** Selected metrics in display order. */
export const selectedMetrics = (ids: string[]) => OVERLAY_METRICS.filter((metric) => ids.includes(metric.id));
