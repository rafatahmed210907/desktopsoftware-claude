import { create } from 'zustand';
import { invoke } from '../lib/bridge';
import type { AppSettings } from '../types/models';

interface SettingsState {
  settings: AppSettings | null;
  loading: boolean;
  load: () => Promise<void>;
  update: (patch: Partial<AppSettings>) => Promise<void>;
}

export const useSettingsStore = create<SettingsState>((set) => ({
  settings: null,
  loading: true,
  load: async () => {
    set({ loading: true });
    const settings = await invoke<AppSettings>('get_settings');
    set({ settings, loading: false });
  },
  update: async (patch) => {
    const settings = await invoke<AppSettings>('update_settings', { patch });
    set({ settings });
  },
}));
