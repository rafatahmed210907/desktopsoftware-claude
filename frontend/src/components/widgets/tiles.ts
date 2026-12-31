/** The tiles of quick settings, as `Tile` in core/config.rs of the widgets. */
export const TILE_LABELS: Record<string, string> = {
  wifi: 'Wi-Fi',
  bluetooth: 'Bluetooth',
  sound: 'Sound',
  power: 'Power',
  quiet: 'Quiet',
  focus: 'Focus',
  theme: 'Dark or light',
  screenshot: 'Screenshot',
  picker: 'Colour picker',
  'night-light': 'Night light',
  displays: 'Displays',
  accessibility: 'Accessibility',
  keyboard: 'Keyboard language',
};
/** So many at the front are large. */
export const LARGE = 4;

/** All tiles in their order; what the list lacks follows behind, as in the widgets. */
export function tileOrder(saved: string[]): string[] {
  const known = [...new Set(saved)].filter((id) => id in TILE_LABELS);
  return [...known, ...Object.keys(TILE_LABELS).filter((id) => !known.includes(id))];
}

/** The same list with two of them in each other's place. */
export function swapped(order: string[], a: number, b: number): string[] {
  const next = [...order];
  [next[a], next[b]] = [order[b]!, order[a]!];
  return next;
}

/** A small one becomes large, in a place whose tile is switched off if there is one, or else in the last large place. */
export function enlarged(order: string[], off: string[], id: string): string[] {
  const unseen = order.slice(0, LARGE).findIndex((other) => off.includes(other));
  return swapped(order, order.indexOf(id), unseen >= 0 ? unseen : LARGE - 1);
}
