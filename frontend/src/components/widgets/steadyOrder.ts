import { useEffect, useMemo } from 'react';

/**
 * All of them in one order: those that are on as the bar has them, and each of
 * the others where it was, behind the one it stood behind. So a row stays in
 * its place when it is switched on or off. `saved`: the order from before.
 * `corner`: the one that belongs at the end, whatever else comes.
 */
export function steadyOrder(saved: string[], on: string[], all: string[], corner?: string): string[] {
  const out = [...on];
  const known = saved.filter((id) => all.includes(id) || on.includes(id));
  known.forEach((id, index) => {
    if (out.includes(id)) return;
    const before = known.slice(0, index).reverse().find((other) => out.includes(other));
    out.splice(before === undefined ? 0 : out.indexOf(before) + 1, 0, id);
  });
  const whole = [...out, ...all.filter((id) => !out.includes(id))];
  // On the bar somebody may have put it elsewhere; then it is left there.
  if (corner === undefined || !whole.includes(corner) || (on.includes(corner) && on.at(-1) !== corner)) return whole;
  return [...whole.filter((id) => id !== corner), corner];
}

/** Those that are on once this one is, too: it comes on at the place its row has. */
export function switchedOn(order: string[], on: string[], id: string): string[] {
  return order.filter((other) => other === id || on.includes(other));
}

function read(key: string): string[] {
  try {
    const found: unknown = JSON.parse(localStorage.getItem(key) ?? '[]');
    return Array.isArray(found) ? found.filter((id) => typeof id === 'string') : [];
  } catch {
    return [];
  }
}

/** The same, remembered on this PC under `key`. */
export function useSteadyOrder(key: string, on: string[], all: string[], corner?: string): string[] {
  const [ons, alls] = [on.join(), all.join()];
  const order = useMemo(() => steadyOrder(read(key), ons ? ons.split(',') : [], alls.split(','), corner), [key, ons, alls, corner]);
  useEffect(() => {
    try {
      localStorage.setItem(key, JSON.stringify(order));
    } catch {
      // Then the rows begin anew the next time.
    }
  }, [key, order]);
  return order;
}
