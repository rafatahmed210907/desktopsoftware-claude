import { create } from 'zustand';

/** Severity of a toast; also picks its color. */
export type NoticeTier = 'high' | 'medium' | 'low';

export interface Notice {
  id: number;
  tier: NoticeTier;
  title: string;
  message?: string;
}

interface NotificationState {
  notices: Notice[];
  notify: (notice: Omit<Notice, 'id'>) => void;
  dismiss: (id: number) => void;
}

let nextId = 1;

export const useNotifications = create<NotificationState>((set) => ({
  notices: [],
  notify: (notice) => {
    const id = nextId++;
    set((state) => ({ notices: [...state.notices.slice(-4), { ...notice, id }] }));
    window.setTimeout(() => {
      set((state) => ({ notices: state.notices.filter((item) => item.id !== id) }));
    }, 6000);
  },
  dismiss: (id) => set((state) => ({ notices: state.notices.filter((item) => item.id !== id) })),
}));

/** Convenience helper usable outside React components. */
export function notify(tier: NoticeTier, title: string, message?: string) {
  useNotifications.getState().notify({ tier, title, ...(message ? { message } : {}) });
}
