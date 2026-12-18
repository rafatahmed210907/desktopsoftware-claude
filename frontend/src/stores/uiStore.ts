import { create } from 'zustand';
import type { ViewId } from '../types/models';

/** How many pages Back can step through. */
const HISTORY_LIMIT = 50;

interface UiState {
  view: ViewId;
  /** Pages behind the current one (most recent last). */
  back: ViewId[];
  /** Pages ahead after going back (most recent last). */
  forward: ViewId[];
  /** Pre-fills a page's search box after navigating from global search. */
  pendingSearch: string | null;
  /** Temporarily expanded while the pointer is over a collapsed sidebar. */
  sidebarPeek: boolean;
  navigate: (view: ViewId) => void;
  /** Alias of `navigate`, kept for existing callers. */
  setView: (view: ViewId) => void;
  goBack: () => void;
  goForward: () => void;
  setPendingSearch: (search: string | null) => void;
  setSidebarPeek: (peek: boolean) => void;
}

export const useUiStore = create<UiState>((set, get) => {
  const navigate = (view: ViewId) => {
    const { view: current, back } = get();
    if (view === current) return;
    set({ view, back: [...back, current].slice(-HISTORY_LIMIT), forward: [] });
  };
  return {
    view: 'dashboard',
    back: [],
    forward: [],
    pendingSearch: null,
    sidebarPeek: false,
    navigate,
    setView: navigate,
    goBack: () => {
      const { back, forward, view } = get();
      const previous = back[back.length - 1];
      if (!previous) return;
      set({ view: previous, back: back.slice(0, -1), forward: [...forward, view] });
    },
    goForward: () => {
      const { back, forward, view } = get();
      const next = forward[forward.length - 1];
      if (!next) return;
      set({ view: next, forward: forward.slice(0, -1), back: [...back, view] });
    },
    setPendingSearch: (pendingSearch) => set({ pendingSearch }),
    setSidebarPeek: (sidebarPeek) => set({ sidebarPeek }),
  };
});
