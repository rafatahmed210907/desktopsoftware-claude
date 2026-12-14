import { create } from 'zustand';
import type { SystemSnapshot } from '../types/metrics';

/** How many samples charts keep in memory (~5 minutes at 1 Hz). */
export const HISTORY_CAPACITY = 300;

interface MetricsState {
  latest: SystemSnapshot | null;
  cpuHistory: number[];
  ramHistory: number[];
  rxHistory: number[];
  txHistory: number[];
  push: (snapshot: SystemSnapshot) => void;
}

function append(history: number[], value: number): number[] {
  const next = [...history, value];
  return next.length > HISTORY_CAPACITY ? next.slice(next.length - HISTORY_CAPACITY) : next;
}

export const useMetricsStore = create<MetricsState>((set) => ({
  latest: null,
  cpuHistory: [],
  ramHistory: [],
  rxHistory: [],
  txHistory: [],
  push: (snapshot) =>
    set((state) => ({
      latest: snapshot,
      cpuHistory: append(state.cpuHistory, snapshot.cpu.usagePercent),
      ramHistory: append(state.ramHistory, snapshot.memory.usagePercent),
      rxHistory: append(state.rxHistory, snapshot.network.rxBytesPerSec),
      txHistory: append(state.txHistory, snapshot.network.txBytesPerSec),
    })),
}));
