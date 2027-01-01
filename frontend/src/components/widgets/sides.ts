import type { BarSide, WidgetOptions } from '../../types/widgets';
import { together } from './groups';

const RANK: Record<BarSide, number> = { left: 0, middle: 1, right: 2 };

/**
 * Where a widget stands while the bar is spread out: what was chosen for it or
 * for one in the same pill, or the side it has in the order. Until then the
 * apps are in the middle, with the greeting if it is their neighbour. The
 * widgets decide the same way (Bar::flank).
 */
export function sideOf(id: string, order: string[], options: WidgetOptions): BarSide {
  const one = together(options);
  const ours = (other: string) => other === id || one(other, id);
  const told = order.filter(ours).map((other) => options.barSides[other]).find(Boolean);
  if (told) return told;
  const greets = Math.abs(order.indexOf('pill') - order.indexOf('apps')) === 1 && order.includes('pill') && order.includes('apps');
  const inner = (other: string) => other === 'apps' || one(other, 'apps') || (greets && other === 'pill');
  if (order.some((other) => ours(other) && inner(other))) return 'middle';
  return order.findIndex(ours) < order.findIndex(inner) ? 'left' : 'right';
}

/** The widgets of each side, or nothing if none was chosen. */
export function bySide(order: string[], options: WidgetOptions): Record<BarSide, string[]> | undefined {
  if (!options.atEdges || Object.keys(options.barSides).length === 0) return undefined;
  const sides = order.map((id) => [id, RANK[sideOf(id, order, options)]] as const);
  const on = (rank: number) => sides.filter(([, own]) => own === rank).map(([id]) => id);
  return { left: on(0), middle: on(1), right: on(2) };
}
