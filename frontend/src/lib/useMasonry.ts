import { useLayoutEffect, useRef } from 'react';

/** Grid classes for a masonry bento: 1px rows, no row gap, dense packing. */
export const MASONRY_GRID = 'grid auto-rows-[1px] grid-flow-row-dense gap-x-3.5';
/** Vertical space under each card (the grid has no row gap). */
const GAP = 14;

/**
 * Makes a card in a MASONRY_GRID span exactly its own height, so a card
 * with 2 items is short and one with 10 is tall, and later cards fill the
 * holes. Re-measures whenever the card's content changes size.
 */
export function useMasonrySpan<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const fit = () => {
      const inner = el.firstElementChild as HTMLElement | null;
      const height = (inner ?? el).getBoundingClientRect().height;
      el.style.gridRowEnd = `span ${Math.max(1, Math.ceil(height + GAP))}`;
    };
    fit();
    // No ResizeObserver (tests, very old engines): keep the first measurement.
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(fit);
    observer.observe(el.firstElementChild ?? el);
    return () => observer.disconnect();
  }, []);
  return ref;
}
