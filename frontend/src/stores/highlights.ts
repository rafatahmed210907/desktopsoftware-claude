import { create } from 'zustand';
import { version as appVersion } from '../../package.json';
import { routeFor } from '../components/app-shell/routes';
import type { AppMode } from '../components/app-shell/routes';
import { HIGHLIGHTS } from '../data/highlights';
import type { ViewId } from '../types/models';

/** Written by WhatsNew at every start, since long before there were highlights. */
export const SEEN_VERSION = 'aio-last-seen-version';
const FROM = 'aio-highlights-from';
const SEEN = 'aio-highlights-seen';
const OFF = 'aio-highlights-off';
/** The last version without them. */
const BEFORE = '1.6.1';

const numbers = (version: string) => version.split('-')[0]!.split('.').map(Number);
export function newer(a: string, b: string): boolean {
  const [x, y] = [numbers(a), numbers(b)];
  for (let i = 0; i < 3; i += 1) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) > (y[i] ?? 0);
  return false;
}

/**
 * The version this PC came from. Who starts the app for the first time has
 * nothing that is new, and who had it before there were highlights comes from
 * the last version without them at most.
 */
export function from(): string {
  const kept = localStorage.getItem(FROM);
  if (kept) return kept;
  const had = localStorage.getItem(SEEN_VERSION);
  const start = !had ? appVersion : newer(had, BEFORE) ? BEFORE : had;
  localStorage.setItem(FROM, start);
  return start;
}
const list = (key: string) => (localStorage.getItem(key) ?? '').split(',').filter(Boolean);

function read(): { on: boolean; fresh: string[] } {
  try {
    const [start, seen] = [from(), list(SEEN)];
    return { on: localStorage.getItem(OFF) === null, fresh: HIGHLIGHTS.filter((item) => newer(item.version, start) && !seen.includes(item.id)).map((item) => item.id) };
  } catch {
    return { on: false, fresh: [] };
  }
}

interface State {
  /** The wish of the user; on by default. */
  on: boolean;
  /** What is new and has not been seen yet. */
  fresh: string[];
  setOn: (on: boolean) => void;
  see: (ids: string[]) => void;
  /** Marks what the newest version has brought once more. */
  again: () => void;
}

const keep = (key: string, value: string | null) => {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    // Then they are marked again at the next start.
  }
};

export const useHighlights = create<State>((set, get) => ({
  ...read(),
  setOn: (on) => {
    keep(OFF, on ? null : '1');
    set({ on });
  },
  see: (ids) => {
    const fresh = get().fresh.filter((id) => !ids.includes(id));
    if (fresh.length === get().fresh.length) return;
    keep(SEEN, [...new Set([...list(SEEN), ...ids])].join(','));
    set({ fresh });
  },
  again: () => {
    const last = HIGHLIGHTS.at(-1)?.version;
    const ids = HIGHLIGHTS.filter((item) => item.version === last).map((item) => item.id);
    keep(SEEN, list(SEEN).filter((id) => !ids.includes(id)).join(','));
    keep(OFF, null);
    set({ on: true, fresh: ids });
  },
}));

/** How many new things there are on a page, or in a section of the app. */
export function useNewOn(where: { view: ViewId } | { mode: AppMode } | { views: ViewId[] }): number {
  return useHighlights(({ on, fresh }) => (on ? HIGHLIGHTS.filter((item) => fresh.includes(item.id)
    && ('view' in where ? item.view === where.view : 'views' in where ? where.views.includes(item.view) : routeFor(item.view).mode === where.mode)).length : 0));
}
