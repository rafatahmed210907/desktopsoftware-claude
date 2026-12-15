import { create } from 'zustand';

export type ChangeKind = 'modified' | 'added' | 'deleted';

/** One staged change waiting for review. */
export interface StagedChange {
  id: string;
  section: string;
  label: string;
  kind: ChangeKind;
  before?: string;
  after?: string;
  /** Runs when the change is accepted. */
  apply: () => Promise<void> | void;
  /** Reverts any local staging state. */
  discard?: () => void;
}

interface ChangesState {
  changes: StagedChange[];
  stage: (change: Omit<StagedChange, 'id'> & { id?: string }) => void;
  /** The staged value for a section + label, if any. */
  stagedValue: (section: string, label: string) => string | undefined;
  discard: (id: string) => void;
  discardSection: (section: string) => void;
  discardAll: () => void;
  save: (id: string) => Promise<void>;
  saveSection: (section: string) => Promise<void>;
  saveAll: () => Promise<void>;
}

export const useChanges = create<ChangesState>((set, get) => ({
  changes: [],
  stage: (change) => {
    const id = change.id ?? `${change.section}:${change.label}`;
    set((state) => ({
      changes: [...state.changes.filter((item) => item.id !== id), { ...change, id }],
    }));
  },
  stagedValue: (section, label) => {
    const change = get().changes.find((item) => item.section === section && item.label === label);
    return change?.after;
  },
  discard: (id) => {
    get()
      .changes.find((item) => item.id === id)
      ?.discard?.();
    set((state) => ({ changes: state.changes.filter((item) => item.id !== id) }));
  },
  discardSection: (section) => {
    for (const change of get().changes.filter((item) => item.section === section)) {
      change.discard?.();
    }
    set((state) => ({ changes: state.changes.filter((item) => item.section !== section) }));
  },
  discardAll: () => {
    for (const change of get().changes) change.discard?.();
    set({ changes: [] });
  },
  save: async (id) => {
    const change = get().changes.find((item) => item.id === id);
    if (!change) return;
    await change.apply();
    set((state) => ({ changes: state.changes.filter((item) => item.id !== id) }));
  },
  saveSection: async (section) => {
    for (const change of get().changes.filter((item) => item.section === section)) {
      await get().save(change.id);
    }
  },
  saveAll: async () => {
    for (const change of [...get().changes]) {
      await get().save(change.id);
    }
  },
}));
