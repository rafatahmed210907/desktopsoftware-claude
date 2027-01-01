import type { WidgetOptions } from '../../types/widgets';
import { formOf } from './forms';
import { together } from './groups';

/** No smaller than that, or it could not be read. */
export const LEAST_FIT = 0.7;

export const SIZE = { small: 0.88, normal: 1, large: 1.14, larger: 1.3 } as const;

/** Usual widths of the islands; the same as in the widgets (smooth_core::layout). */
const WIDTHS: Record<string, number> = {
  status: 230, pill: 190, apps: 388, memory: 134, cpu: 135, gpu: 126, heat: 124, disk: 134, network: 168, github: 192, 'screen-time': 144, ai: 40, wallpaper: 40, 'show-desktop': 40, 'task-manager': 72, batteries: 150, voice: 40, music: 40, search: 40, downloads: 230, steam: 98,
};

/** About how many places in each have room between two things. */
const SPACES: Record<string, number> = {
  apps: 8, status: 3, downloads: 3, pill: 2, cpu: 2, gpu: 2, heat: 2, network: 2, github: 2, 'task-manager': 2, batteries: 2, memory: 1.7, disk: 1.7, 'screen-time': 1, steam: 1,
};

/** The number of pinned tray icons, and the forms of the widgets if they have any. */
export interface Inside {
  tray: number;
  forms: WidgetOptions['forms'];
  /** How much smaller all of them are; 1 if they are not. */
  fit?: number;
}
const insideOf = (inside: number | Inside): Inside => (typeof inside === 'number' ? { tray: inside, forms: {} } : inside);

/** What islands take next to each other, with the gap after each. */
function side(islands: string[], inside: Inside): number {
  const { tray, forms, fit = 1 } = inside;
  const widths = islands.filter((id) => id !== 'tray' || tray > 0).map((id) => {
    const { scale, padding, spacing } = formOf(forms, id);
    const usual = id === 'tray' ? 12 + 32 * tray : (WIDTHS[id] ?? 140);
    return (usual + 2 * padding + (id === 'tray' ? tray - 1 : (SPACES[id] ?? 0)) * spacing) * scale * fit;
  });
  return widths.reduce((sum, width) => sum + width + 8, 0);
}

function sides(islands: string[], inside: Inside, together: Together): [number, number] {
  const [from, to] = middle(islands, together);
  return [side(islands.slice(0, from), inside), side(islands.slice(to), inside)];
}

type Together = (a: string, b: string) => boolean;
const ALONE: Together = () => false;

/** From where to where the apps stand, with all that is in one pill with them. */
function middle(islands: string[], together: Together): [number, number] {
  const ours = (id: string) => id === 'apps' || together(id, 'apps');
  return [islands.findIndex(ours), islands.map(ours).lastIndexOf(true) + 1];
}

/** With the apps in the middle of the screen, both sides get as much as the longer one needs. */
function centredNeeds(islands: string[], inside: Inside, together: Together): number {
  const [from, to] = middle(islands, together);
  return side(islands.slice(from, to), inside) - 8 + 2 * (Math.max(...sides(islands, inside, together)) + 8);
}

/** Several widgets in one pill can't be shared out between both sides. */
export const hasGroups = (islands: string[], together: Together) => islands.some((id, k) => k > 0 && together(islands[k - 1]!, id));
/** How much longer one side may be, before the row stands in the middle as a whole. */
const UNEVEN = 300;

/** Whether the apps stand in the middle of the screen, or the whole row does. */
export function appsInMiddle(islands: string[], inside: number | Inside, width: number, together: Together): boolean {
  const all = insideOf(inside);
  if (!islands.includes('apps') || !hasGroups(islands, together)) return islands.includes('apps');
  const [before, after] = sides(islands, all, together);
  return centredNeeds(islands, all, together) <= width && Math.abs(before - after) <= UNEVEN;
}

/**
 * The order in which the islands are shown on a screen of this width, with the
 * apps in the middle: what has no room on its side goes over to the end of the
 * other one, the outermost first. `together`: two of them are in one pill,
 * which goes as a whole or not at all.
 */
export function balanced(islands: string[], inside: number | Inside, width: number, together: Together = ALONE): string[] {
  const all = insideOf(inside);
  let order = islands;
  while (order.includes('apps') && centredNeeds(order, all, together) > width) {
    const [apps, rest] = middle(order, together);
    const [before, after] = sides(order, all, together);
    const left = before >= after;
    // The button for the desktop keeps its corner.
    const end = order.length - (order.at(-1) === 'show-desktop' ? 1 : 0);
    const from = left ? Array.from({ length: apps }, (_, k) => k) : Array.from({ length: Math.max(0, end - rest) }, (_, k) => end - 1 - k);
    const now = centredNeeds(order, all, together);
    const next = from
      .map((k) => {
        const block = order.filter((id) => id === order[k] || together(id, order[k]!));
        if (order.indexOf(block.at(-1)!) >= end) return order;
        const others = order.filter((id) => !block.includes(id));
        others.splice(left ? end - block.length : 0, 0, ...block);
        return others;
      })
      .find((candidate) => centredNeeds(candidate, all, together) < now);
    if (!next) break;
    order = next;
  }
  return order;
}

export interface Fit {
  /** The size of the widgets at which everything fits, 1 if it does as it is. What opens from them keeps its size. */
  size: number;
  /** Not even the smallest size is enough. */
  full: boolean;
}

/** `width`: of the screen, in the pixels a page has. */
export function barFit(islands: string[], icons: number, options: Pick<WidgetOptions, 'size' | 'appsInMiddle' | 'combine' | 'groups' | 'forms'>, width: number): Fit {
  const room = width / SIZE[options.size];
  // Downloads are only there now and then, and the bar does not change its size for them.
  islands = islands.filter((id) => id !== 'downloads');
  const one = together(options);
  /** The gaps between them stay as they are. */
  const fits = (fit: number) => {
    const inside = { tray: icons, forms: options.forms, fit };
    const row = side(islands, inside) + 8;
    const centred = options.appsInMiddle && islands.includes('apps') ? centredNeeds(balanced(islands, inside, room, one), inside, one) : row;
    // Then the whole row is in the middle, rather than small.
    return (hasGroups(islands, one) ? Math.min(row, centred) : centred) <= room;
  };
  for (let size = 100; size >= LEAST_FIT * 100; size -= 1) if (fits(size / 100)) return { size: size / 100, full: false };
  return { size: LEAST_FIT, full: true };
}

/** "11%" for a size of 0.89. */
export const smaller = (size: number) => `${Math.round((1 - size) * 100)}%`;
