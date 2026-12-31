import { create } from 'zustand';
import type { WidgetOptions } from '../types/widgets';

interface BarEditorState {
  /** The widget that is being changed. */
  chosen: string | null;
  /** What was changed and not saved yet. It is kept while another page is open. */
  draft: WidgetOptions['forms'] | null;
  choose: (id: string | null) => void;
  setDraft: (draft: WidgetOptions['forms'] | null) => void;
}

/** The editor on the page Bar, opened from the picture and from the list. */
export const useBarEditor = create<BarEditorState>((set) => ({
  chosen: null,
  draft: null,
  choose: (chosen) => set({ chosen }),
  setDraft: (draft) => set({ draft }),
}));
