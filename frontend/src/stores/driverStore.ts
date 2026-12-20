import { create } from 'zustand';
import { invoke } from '../lib/bridge';
import type { DeviceDriver, InstallOutcome, ScanReport } from '../types/drivers';

type Phase = 'idle' | 'scanning' | 'installing';

interface DriverState {
  report: ScanReport | null;
  /** Instant device list (no online check), shown before the first scan. */
  inventory: DeviceDriver[] | null;
  loaded: boolean;
  phase: Phase;
  error: string | null;
  /** Scans the user asked to stop: the result is discarded when it lands. */
  cancelledScan: number;
  scanToken: number;
  loadLast: () => Promise<void>;
  loadInventory: () => Promise<void>;
  scan: () => Promise<void>;
  stopScan: () => void;
  install: (updateIds: string[], restorePoint: boolean) => Promise<InstallOutcome | null>;
  setIgnored: (updateId: string, ignore: boolean) => Promise<void>;
}

/** Driver Booster scan state, shared by the Scan page and the sidebar card. */
export const useDriverStore = create<DriverState>((set, get) => ({
  report: null,
  inventory: null,
  loaded: false,
  phase: 'idle',
  error: null,
  cancelledScan: 0,
  scanToken: 0,
  loadLast: async () => {
    if (get().loaded) return;
    try {
      const report = await invoke<ScanReport | null>('drivers_last_scan');
      set({ report, loaded: true });
    } catch {
      set({ loaded: true });
    }
  },
  loadInventory: async () => {
    try {
      set({ inventory: await invoke<DeviceDriver[]>('drivers_inventory') });
    } catch (error) {
      set({ error: String(error) });
    }
  },
  scan: async () => {
    if (get().phase !== 'idle') return;
    const token = get().scanToken + 1;
    set({ phase: 'scanning', error: null, scanToken: token });
    try {
      const report = await invoke<ScanReport>('drivers_scan');
      if (get().cancelledScan === token) return;
      set({ report, loaded: true });
    } catch (error) {
      if (get().cancelledScan !== token) set({ error: String(error) });
    } finally {
      if (get().scanToken === token) set({ phase: 'idle' });
    }
  },
  stopScan: () => set((state) => ({ cancelledScan: state.scanToken, phase: 'idle' })),
  install: async (updateIds, restorePoint) => {
    set({ phase: 'installing', error: null });
    try {
      const outcome = await invoke<InstallOutcome>('drivers_install', { updateIds, restorePoint });
      const report = await invoke<ScanReport | null>('drivers_last_scan');
      set({ report });
      return outcome;
    } catch (error) {
      set({ error: String(error) });
      return null;
    } finally {
      set({ phase: 'idle' });
    }
  },
  setIgnored: async (updateId, ignore) => {
    const report = await invoke<ScanReport | null>('drivers_set_ignored', { updateId, ignore });
    set({ report });
  },
}));

/** Updates available in a report (matched + unmatched, ignoring hidden ones). */
export function updateCount(report: ScanReport | null): number {
  if (!report) return 0;
  return report.items.filter((item) => item.status === 'outdated').length + report.unmatchedOffers.length;
}

export function issueCount(report: ScanReport | null): number {
  if (!report) return 0;
  return updateCount(report) + report.items.filter((item) => item.status === 'missing' || item.status === 'problem').length;
}
