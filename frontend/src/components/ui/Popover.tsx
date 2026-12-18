import { AnimatePresence, motion } from 'motion/react';
import { useEffect, useLayoutEffect, useRef } from 'react';
import type { ReactNode, RefObject } from 'react';
import { cn } from '../../lib/cn';
import { popover } from '../../lib/motion';
import { Portal } from './Portal';

export interface PopoverProps {
  open: boolean;
  onClose: () => void;
  anchorRef: RefObject<HTMLElement | null>;
  children: ReactNode;
  /** Which anchor edge the panel lines up with. */
  align?: 'start' | 'end';
  className?: string;
  label: string;
}

const GAP = 8;
const MARGIN = 8;

/**
 * Glass panel anchored below an element (notification center, account
 * menus). Closes on outside press and Escape, flips above when needed.
 */
export function Popover({ open, onClose, anchorRef, children, align = 'end', className, label }: PopoverProps) {
  const panelRef = useRef<HTMLDivElement>(null);

  // Position after layout so the panel's own size is known; written straight
  // to the element so the first painted frame is already in place.
  useLayoutEffect(() => {
    if (!open) return;
    const panel = panelRef.current;
    const anchor = anchorRef.current;
    if (!panel || !anchor) return;
    const a = anchor.getBoundingClientRect();
    const p = panel.getBoundingClientRect();
    let left = align === 'end' ? a.right - p.width : a.left;
    left = Math.min(Math.max(MARGIN, left), window.innerWidth - p.width - MARGIN);
    let top = a.bottom + GAP;
    if (top + p.height > window.innerHeight - MARGIN) top = Math.max(MARGIN, a.top - GAP - p.height);
    panel.style.left = `${left}px`;
    panel.style.top = `${top}px`;
    panel.style.transformOrigin = align === 'end' ? 'top right' : 'top left';
  }, [open, align, anchorRef]);

  useEffect(() => {
    if (!open) return;
    const onPointer = (event: PointerEvent) => {
      const target = event.target as Node;
      if (panelRef.current?.contains(target) || anchorRef.current?.contains(target)) return;
      onClose();
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        onClose();
        anchorRef.current?.focus();
      }
    };
    window.addEventListener('pointerdown', onPointer, true);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('pointerdown', onPointer, true);
      window.removeEventListener('keydown', onKey);
    };
  }, [open, onClose, anchorRef]);

  return (
    <Portal>
      <AnimatePresence>
        {open && (
          <motion.div
            ref={panelRef}
            role="dialog"
            aria-label={label}
            variants={popover}
            initial="hidden"
            animate="show"
            exit="exit"
            className={cn('glass-raised fixed z-50 overflow-hidden', className)}
            style={{ left: -9999, top: -9999 }}
          >
            {children}
          </motion.div>
        )}
      </AnimatePresence>
    </Portal>
  );
}
