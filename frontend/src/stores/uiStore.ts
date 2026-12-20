import { create } from 'zustand';
import { MODE_HOME, routeFor } from '../components/app-shell/routes';
import type { AppMode } from '../components/app-shell/routes';
import type { ViewId } from '../types/models';

/** How many pages Back can step through. */
const HISTORY_LIMIT = 50;

interface UiState {
  view: ViewId;
  /** Which sidebar is showing: the Utility tools or Driver Booster. */
  mode: AppMode;
  /** Last page visited in each mode, so switching back returns there. */
  lastView: Record<AppMode, ViewId>;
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
  /** Switches sidebars and opens that mode's last page. */
  switchMode: (mode: AppMode) => void;
  goBack: () => void;
  goForward: () => void;
  setPendingSearch: (search: string | null) => void;
  setSidebarPeek: (peek: boolean) => void;
}

/** Mode and remembered page after showing `view` (shared pages keep the mode). */
function placeView(view: ViewId, state: Pick<UiState, 'mode' | 'lastView'>): Pick<UiState, 'view' | 'mode' | 'lastView'> {
  const pageMode = routeFor(view).mode;
  if (pageMode === 'shared') return { view, mode: state.mode, lastView: state.lastView };
  return { view, mode: pageMode, lastView: { ...state.lastView, [pageMode]: view } };
}

export const useUiStore = create<UiState>((set, get) => {
  const navigate = (view: ViewId) => {
    const state = get();
    if (view === state.view) return;
    set({ ...placeView(view, state), back: [...state.back, state.view].slice(-HISTORY_LIMIT), forward: [] });
  };
  return {
    view: 'dashboard',
    mode: 'utility',
    lastView: { ...MODE_HOME },
    back: [],
    forward: [],
    pendingSearch: null,
    sidebarPeek: false,
    navigate,
    setView: navigate,
    switchMode: (mode) => {
      const state = get();
      if (mode === state.mode && routeFor(state.view).mode === mode) return;
      navigate(state.lastView[mode]);
      set({ mode });
    },
    goBack: () => {
      const state = get();
      const previous = state.back[state.back.length - 1];
      if (!previous) return;
      set({ ...placeView(previous, state), back: state.back.slice(0, -1), forward: [...state.forward, state.view] });
    },
    goForward: () => {
      const state = get();
      const next = state.forward[state.forward.length - 1];
      if (!next) return;
      set({ ...placeView(next, state), forward: state.forward.slice(0, -1), back: [...state.back, state.view] });
    },
    setPendingSearch: (pendingSearch) => set({ pendingSearch }),
    setSidebarPeek: (sidebarPeek) => set({ sidebarPeek }),
  };
});
