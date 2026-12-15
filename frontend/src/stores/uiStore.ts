import { create } from 'zustand';
import type { ViewId } from '../types/models';

interface UiState {
  view: ViewId;
  sidebarExpanded: boolean;
  /** Pre-fills a page's search box after navigating from global search. */
  pendingSearch: string | null;
  setView: (view: ViewId) => void;
  toggleSidebar: () => void;
  setSidebarExpanded: (expanded: boolean) => void;
  setPendingSearch: (search: string | null) => void;
}

export const useUiStore = create<UiState>((set) => ({
  view: 'dashboard',
  sidebarExpanded: false,
  pendingSearch: null,
  setView: (view) => set({ view }),
  toggleSidebar: () => set((state) => ({ sidebarExpanded: !state.sidebarExpanded })),
  setSidebarExpanded: (sidebarExpanded) => set({ sidebarExpanded }),
  setPendingSearch: (pendingSearch) => set({ pendingSearch }),
}));
