import { create } from 'zustand';
import type { ViewId } from '../types/models';

interface UiState {
  view: ViewId;
  sidebarExpanded: boolean;
  setView: (view: ViewId) => void;
  toggleSidebar: () => void;
  setSidebarExpanded: (expanded: boolean) => void;
}

export const useUiStore = create<UiState>((set) => ({
  view: 'dashboard',
  sidebarExpanded: false,
  setView: (view) => set({ view }),
  toggleSidebar: () => set((state) => ({ sidebarExpanded: !state.sidebarExpanded })),
  setSidebarExpanded: (sidebarExpanded) => set({ sidebarExpanded }),
}));
