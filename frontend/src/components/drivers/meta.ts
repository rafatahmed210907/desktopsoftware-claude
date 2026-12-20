import {
  Bluetooth,
  Camera,
  CircuitBoard,
  Cpu,
  HardDrive,
  Keyboard,
  Monitor,
  Network,
  Printer,
  Puzzle,
  Usb,
  Volume2,
} from 'lucide-react';
import type { ComponentType } from 'react';
import type { DeviceDriver, DriverCategory, DriverStatus, ScanItem } from '../../types/drivers';
import type { Tone } from '../ui/tone';

type Icon = ComponentType<{ size?: number; className?: string; strokeWidth?: number; 'aria-hidden'?: boolean }>;

export const CATEGORY_META: Record<DriverCategory, { label: string; icon: Icon }> = {
  processor: { label: 'Processor', icon: Cpu },
  display: { label: 'Graphics', icon: Monitor },
  audio: { label: 'Audio', icon: Volume2 },
  network: { label: 'Network', icon: Network },
  bluetooth: { label: 'Bluetooth', icon: Bluetooth },
  storage: { label: 'Storage', icon: HardDrive },
  system: { label: 'Chipset & system', icon: CircuitBoard },
  usb: { label: 'USB', icon: Usb },
  input: { label: 'Input', icon: Keyboard },
  printer: { label: 'Printers', icon: Printer },
  camera: { label: 'Cameras', icon: Camera },
  other: { label: 'Other', icon: Puzzle },
};

export const CATEGORY_ORDER: DriverCategory[] = [
  'processor',
  'display',
  'audio',
  'network',
  'bluetooth',
  'storage',
  'usb',
  'input',
  'camera',
  'printer',
  'system',
  'other',
];

export const STATUS_META: Record<DriverStatus, { label: string; tone: Tone | 'neutral' }> = {
  outdated: { label: 'Update available', tone: 'warn' },
  missing: { label: 'Missing driver', tone: 'bad' },
  problem: { label: 'Problem', tone: 'bad' },
  upToDate: { label: 'Up to date', tone: 'good' },
  unchecked: { label: 'Not checked yet', tone: 'neutral' },
};

/** Lower sorts first: things to fix on top. */
export const STATUS_RANK: Record<DriverStatus, number> = { missing: 0, problem: 1, outdated: 2, unchecked: 3, upToDate: 4 };

/** Hardware vendor of a device, from its name, manufacturer and driver provider. */
export function vendorOf(device: Pick<DeviceDriver, 'name' | 'manufacturer' | 'provider'>): string | null {
  const text = `${device.name} ${device.manufacturer} ${device.provider}`.toLowerCase();
  if (text.includes('nvidia')) return 'NVIDIA';
  if (/\bamd\b|radeon|ryzen|advanced micro devices/.test(text)) return 'AMD';
  if (text.includes('intel')) return 'Intel';
  if (text.includes('realtek')) return 'Realtek';
  if (text.includes('qualcomm') || text.includes('atheros')) return 'Qualcomm';
  if (text.includes('mediatek')) return 'MediaTek';
  if (text.includes('broadcom')) return 'Broadcom';
  if (text.includes('samsung')) return 'Samsung';
  if (text.includes('logitech')) return 'Logitech';
  if (text.includes('microsoft')) return 'Microsoft';
  return null;
}

/** Vendor driver pages for GPUs, where vendors often ship newer drivers than Windows Update. */
export function vendorDriverUrl(name: string, manufacturer: string): string | null {
  const vendor = vendorOf({ name, manufacturer, provider: '' });
  if (vendor === 'NVIDIA') return 'https://www.nvidia.com/en-us/drivers/';
  if (vendor === 'AMD') return 'https://www.amd.com/en/support/download/drivers.html';
  if (vendor === 'Intel') return 'https://www.intel.com/content/www/us/en/support/detect.html';
  return null;
}

/** Identical devices (e.g. one "Processor" per CPU thread) shown as one row. */
export interface GroupedItem {
  item: ScanItem;
  count: number;
}

export function groupItems(items: ScanItem[]): GroupedItem[] {
  const groups = new Map<string, GroupedItem>();
  for (const item of items) {
    const key = [item.device.name, item.device.version, item.device.inf, item.status, item.offer?.updateId ?? ''].join('|');
    const existing = groups.get(key);
    if (existing) existing.count += 1;
    else groups.set(key, { item, count: 1 });
  }
  return [...groups.values()];
}

/** Rows before the first scan: every device, update status unknown. */
export function inventoryItems(devices: DeviceDriver[]): ScanItem[] {
  return devices.map((device) => {
    let status: DriverStatus = 'unchecked';
    if (device.problemCode === 28) status = 'missing';
    else if (device.problemCode !== 0 && device.problemCode !== 22) status = 'problem';
    return { device, status, offer: null, ignored: false };
  });
}

/**
 * Tile widths (of 12 columns) that lock together with no holes: one or two
 * devices want a third, a handful want half, big categories a full row. Tiles
 * fill rows left to right, and the last tile of each row widens to close the
 * row, like a bento box.
 */
export function packTiles(counts: number[]): number[] {
  const want = (count: number) => (counts.length === 1 || count > 6 ? 12 : count > 2 ? 6 : 4);
  const widths: number[] = [];
  let rowStart = 0;
  let used = 0;
  const closeRow = () => {
    const last = widths.length - 1;
    if (last >= rowStart) widths[last] = (widths[last] ?? 0) + (12 - used);
    rowStart = widths.length;
    used = 0;
  };
  counts.forEach((count) => {
    const width = want(count);
    if (used + width > 12) closeRow();
    widths.push(width);
    used += width;
  });
  closeRow();
  return widths;
}
