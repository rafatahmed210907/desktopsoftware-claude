/** Live state of a debloat item (see the `debloat_status` command). */
export type ItemState = 'active' | 'removed' | 'failed' | 'absent';

export interface DebloatStatus {
  active: string[];
  revertible: string[];
  removed: string[];
  notInstalled: string[];
  failed: { id: string; detail: string }[];
}

export interface StatusView {
  stateOf: (id: string) => ItemState | null;
  revertible: Set<string>;
  failure: (id: string) => string | undefined;
}

/** Failure wins (it's the latest attempt), then removed, active, not installed. */
export function statusView(status: DebloatStatus | null): StatusView {
  const failed = new Map((status?.failed ?? []).map((item) => [item.id, item.detail]));
  const removed = new Set(status?.removed);
  const active = new Set(status?.active);
  const absent = new Set(status?.notInstalled);
  return {
    stateOf: (id) => (failed.has(id) ? 'failed' : removed.has(id) ? 'removed' : active.has(id) ? 'active' : absent.has(id) ? 'absent' : null),
    revertible: new Set(status?.revertible),
    failure: (id) => failed.get(id),
  };
}

/** Chip text, color token and row tint per state. */
export const STATE_META: Record<ItemState, { label: string; color: string; rgb: string }> = {
  active: { label: 'Active', color: 'var(--good)', rgb: 'var(--good-rgb)' },
  removed: { label: 'Removed', color: 'var(--removed)', rgb: 'var(--removed-rgb)' },
  failed: { label: 'Failed', color: 'var(--bad)', rgb: 'var(--bad-rgb)' },
  absent: { label: 'Not on this PC', color: 'var(--faint)', rgb: 'var(--faint-rgb)' },
};
