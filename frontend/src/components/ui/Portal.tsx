import { createPortal } from 'react-dom';
import type { ReactNode } from 'react';

/** Renders overlays at the end of <body> so no card's overflow clips them. */
export function Portal({ children }: { children: ReactNode }) {
  return createPortal(children, document.body);
}
