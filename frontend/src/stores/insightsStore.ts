import { create } from 'zustand';
import { isHere } from '../components/app-shell/routes';
import { invoke } from '../lib/bridge';
import { cachedInvoke, invalidate } from '../lib/cache';
import type { DiskInfo } from '../types/metrics';
import type { CleanTarget, DebloatItem, StartupEntry } from '../types/maintenance';
import type { UpdateStatus } from '../types/update';

export interface PowerPlan {
  guid: string;
  name: string;
  active: boolean;
}

export interface JunkEstimate {
  target: CleanTarget;
  bytes: number;
  files: number;
}

/** Cleaner targets measured for the dashboard's junk estimate. */
export const JUNK_TARGETS: CleanTarget[] = ['userTemp', 'windowsTemp', 'recycleBin', 'chromeCache', 'edgeCache', 'shaderCache', 'crashDumps', 'windowsUpdateCache'];

interface InsightsState {
  disks: DiskInfo[] | null;
  junk: JunkEstimate[] | null;
  startup: StartupEntry[] | null;
  debloatApplied: string[] | null;
  debloatTotal: number | null;
  update: UpdateStatus | null;
  powerPlans: PowerPlan[] | null;
  visualMode: number | null;
  loadedAtMs: number | null;
  loading: boolean;
  /** Reloads everything in parallel; each source fails independently. */
  refresh: () => Promise<void>;
  refreshJunk: () => Promise<void>;
  refreshPower: () => Promise<void>;
  refreshDebloat: () => Promise<void>;
  refreshStartup: () => Promise<void>;
  // Pages that load or change one of these write it back, so the dashboard
  // and the sidebar never show an older state than the page.
  setStartup: (startup: StartupEntry[]) => void;
  setUpdate: (update: UpdateStatus) => void;
  setPowerPlans: (powerPlans: PowerPlan[]) => void;
  setVisualMode: (mode: number) => void;
}

async function settle<T>(promise: Promise<T>): Promise<T | null> {
  try {
    return await promise;
  } catch {
    return null;
  }
}

async function measureJunk(): Promise<JunkEstimate[]> {
  const found = await settle(invoke<{ bytes: number; files: number }[]>('clean_measure', { targets: JUNK_TARGETS }));
  return JUNK_TARGETS.map((target, index) => ({ target, bytes: found?.[index]?.bytes ?? 0, files: found?.[index]?.files ?? 0 }));
}

/**
 * Cross-page facts about the PC (disks, junk, startup, tweaks, updates,
 * power) loaded once and shared by the dashboard and sidebar badges.
 */
export const useInsights = create<InsightsState>((set, get) => ({
  disks: null,
  junk: null,
  startup: null,
  debloatApplied: null,
  debloatTotal: null,
  update: null,
  powerPlans: null,
  visualMode: null,
  loadedAtMs: null,
  loading: false,
  refresh: async () => {
    if (get().loading) return;
    set({ loading: true });
    const before = get();
    // A page may have written something newer while this was loading, and a
    // source that fails now does not wipe what is known.
    const latest = <K extends keyof InsightsState>(key: K, loaded: InsightsState[K] | null): InsightsState[K] =>
      get()[key] === before[key] ? (loaded ?? before[key]) : get()[key];
    const [disks, startup, applied, catalog, update, powerPlans, effects] = await Promise.all([
      settle(invoke<DiskInfo[]>('list_disks')),
      isHere('startup') ? settle(invoke<StartupEntry[]>('startup_list')) : null,
      isHere('debloat') ? settle(invoke<string[]>('debloat_applied')) : null,
      isHere('debloat') ? settle(invoke<DebloatItem[]>('debloat_list')) : null,
      settle(invoke<UpdateStatus>('updater_status')),
      settle(invoke<PowerPlan[]>('power_plans_list')),
      settle(invoke<{ mode: number }>('visual_effects_get')),
    ]);
    set({
      disks: latest('disks', disks),
      startup: latest('startup', startup),
      debloatApplied: latest('debloatApplied', applied),
      // Apps are in the catalog, too, but those come back only from the Store.
      debloatTotal: latest('debloatTotal', catalog?.filter((item) => item.kind !== 'appx').length ?? null),
      update: latest('update', update),
      powerPlans: latest('powerPlans', powerPlans),
      visualMode: latest('visualMode', effects?.mode ?? null),
      loadedAtMs: Date.now(),
      loading: false,
    });
    await get().refreshJunk();
  },
  refreshJunk: async () => {
    set({ junk: await measureJunk() });
  },
  refreshPower: async () => {
    invalidate('power_plans_list');
    const powerPlans = await settle(invoke<PowerPlan[]>('power_plans_list'));
    if (powerPlans) set({ powerPlans });
  },
  refreshDebloat: async () => {
    const debloatApplied = await settle(invoke<string[]>('debloat_applied'));
    if (debloatApplied) set({ debloatApplied });
  },
  refreshStartup: async () => {
    invalidate('startup_list');
    const startup = await settle(cachedInvoke<StartupEntry[]>('startup_list'));
    if (startup) set({ startup });
  },
  setStartup: (startup) => set({ startup }),
  setUpdate: (update) => set({ update }),
  setPowerPlans: (powerPlans) => set({ powerPlans }),
  setVisualMode: (visualMode) => set({ visualMode }),
}));

export function totalJunk(junk: JunkEstimate[] | null): number | null {
  return junk === null ? null : junk.reduce((sum, item) => sum + item.bytes, 0);
}
