import { create } from 'zustand';
import { invoke } from '../lib/bridge';
import type { DiskInfo } from '../types/metrics';
import type { CleanPlan, CleanTarget, DebloatItem, StartupEntry, UpdateStatus } from '../types/maintenance';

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
  const plans = await Promise.all(JUNK_TARGETS.map((target) => settle(invoke<CleanPlan>('clean_plan', { target }))));
  return plans.flatMap((plan, index) => {
    const target = JUNK_TARGETS[index];
    if (!target) return [];
    return [{ target, bytes: plan?.totalBytes ?? 0, files: plan?.files.length ?? 0 }];
  });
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
    const [disks, startup, applied, catalog, update, powerPlans, effects] = await Promise.all([
      settle(invoke<DiskInfo[]>('list_disks')),
      settle(invoke<StartupEntry[]>('startup_list')),
      settle(invoke<string[]>('debloat_applied')),
      settle(invoke<DebloatItem[]>('debloat_list')),
      settle(invoke<UpdateStatus>('updater_status')),
      settle(invoke<PowerPlan[]>('power_plans_list')),
      settle(invoke<{ mode: number }>('visual_effects_get')),
    ]);
    set({
      disks,
      startup,
      debloatApplied: applied,
      debloatTotal: catalog?.length ?? null,
      update,
      powerPlans,
      visualMode: effects?.mode ?? null,
      loadedAtMs: Date.now(),
      loading: false,
    });
    await get().refreshJunk();
  },
  refreshJunk: async () => {
    set({ junk: await measureJunk() });
  },
  refreshPower: async () => {
    set({ powerPlans: await settle(invoke<PowerPlan[]>('power_plans_list')) });
  },
  setVisualMode: (visualMode) => set({ visualMode }),
}));

export function totalJunk(junk: JunkEstimate[] | null): number | null {
  return junk === null ? null : junk.reduce((sum, item) => sum + item.bytes, 0);
}
