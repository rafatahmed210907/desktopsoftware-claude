import { told } from '../../lang/say';
import type { LucideIcon } from 'lucide-react';
import {
  AppWindow,
  CalendarClock,
  Cog,
  Cpu,
  EyeOff,
  FolderOpen,
  Gamepad2,
  LayoutGrid,
  LayoutPanelLeft,
  Laptop,
  Package,
  Palette,
  PanelBottom,
  RefreshCw,
  Shapes,
  ShoppingBag,
  Sparkles,
} from 'lucide-react';
import type { DebloatItem } from '../../types/maintenance';

/**
 * Bento rows, top to bottom. Each row shares the 12 columns evenly, so a row
 * of four gets quarter-width cards and a row of three gets thirds. Names are
 * the catalog's category strings.
 */
export const TWEAK_ROWS: string[][] = [
  ['Privacy & Suggested Content', 'System', 'Appearance', 'AI'],
  ['Gaming', 'Start Menu & Search', 'Other'],
  ['Multi-tasking', 'Taskbar', 'File Explorer'],
  ['Windows Update', 'Services', 'Scheduled tasks'],
];

/** App removal groups (see core-debloat/data/labels.json). */
export const APP_ROWS: string[][] = [['Microsoft extras', 'Built-in Windows apps', 'Third-party apps', 'PC maker apps']];

export const CATEGORY_ICON: Record<string, LucideIcon> = {
  'Privacy & Suggested Content': EyeOff,
  System: Cpu,
  Appearance: Palette,
  AI: Sparkles,
  Gaming: Gamepad2,
  'Start Menu & Search': LayoutGrid,
  Other: Shapes,
  'Multi-tasking': LayoutPanelLeft,
  Taskbar: PanelBottom,
  'File Explorer': FolderOpen,
  'Windows Update': RefreshCw,
  Services: Cog,
  'Scheduled tasks': CalendarClock,
  'Microsoft extras': Package,
  'Built-in Windows apps': AppWindow,
  'Third-party apps': ShoppingBag,
  'PC maker apps': Laptop,
};

/** Sentence-case titles where the catalog's category name isn't. */
const CATEGORY_TITLE: Record<string, string> = {
  'Privacy & Suggested Content': 'Privacy & suggested content',
  'Start Menu & Search': 'Start menu & search',
  'Multi-tasking': 'Multitasking',
};

export const categoryTitle = (category: string) => told(CATEGORY_TITLE[category] ?? category);

/** Static class names, so Tailwind sees every one of them. */
const ROW_SPAN: Record<number, string> = { 1: 'xl:col-span-12', 2: 'xl:col-span-6', 3: 'xl:col-span-4', 4: 'xl:col-span-3' };

export interface BentoCell {
  category: string;
  items: DebloatItem[];
  span: string;
}

/**
 * Lay out the categories that have items (after search/filter) on the given
 * rows. Empty categories drop out and the rest of their row widens; a
 * category the layout doesn't know is added in rows of three at the end.
 */
export function bentoCells(rows: string[][], grouped: Map<string, DebloatItem[]>, include: (category: string) => boolean): BentoCell[] {
  const known = new Set(rows.flat());
  const extra = [...grouped.keys()].filter((category) => !known.has(category) && include(category));
  const extraRows = Array.from({ length: Math.ceil(extra.length / 3) }, (_, index) => extra.slice(index * 3, index * 3 + 3));
  return [...rows, ...extraRows].flatMap((row) => {
    const present = row.filter((category) => (grouped.get(category)?.length ?? 0) > 0);
    return present.map((category) => ({ category, items: grouped.get(category) ?? [], span: ROW_SPAN[present.length] ?? 'xl:col-span-4' }));
  });
}
