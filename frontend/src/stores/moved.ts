import { create } from 'zustand';
import { MOVED } from '../data/moved';
import type { Moved } from '../data/moved';
import { from, newer } from './highlights';

const SEEN = 'aio-moved-seen';

/** Only for who knew the old place, and until they have been told. */
function read(): Moved[] {
  try {
    const seen = (localStorage.getItem(SEEN) ?? '').split(',');
    const start = from();
    return MOVED.filter((item) => newer(item.version, start) && !seen.includes(item.id));
  } catch {
    return [];
  }
}

interface State {
  open: Moved[];
  done: (ids: string[]) => void;
}

export const useMoved = create<State>((set, get) => ({
  open: read(),
  done: (ids) => {
    set({ open: get().open.filter((item) => !ids.includes(item.id)) });
    try {
      localStorage.setItem(SEEN, MOVED.filter((item) => !get().open.includes(item)).map((item) => item.id).join(','));
    } catch {
      // Then it is said once more at the next start.
    }
  },
}));
