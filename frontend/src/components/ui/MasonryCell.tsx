import type { ReactNode } from 'react';
import { useMasonrySpan } from '../../lib/useMasonry';

/** A MASONRY_GRID cell: takes the column span, and as many rows as its card is tall. */
export function MasonryCell({ className, children }: { className?: string | undefined; children: ReactNode }) {
  const ref = useMasonrySpan<HTMLDivElement>();
  return (
    <div ref={ref} className={className}>
      {children}
    </div>
  );
}
