import { AnimatePresence, motion } from 'motion/react';
import { useEffect, useId, useRef } from 'react';
import type { ReactNode, RefObject } from 'react';
import { cn } from '../../lib/cn';
import { dialog, fadeTween } from '../../lib/motion';
import { Portal } from './Portal';

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), select, textarea, [tabindex]:not([tabindex="-1"])';

export interface DialogProps {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  description?: ReactNode;
  children?: ReactNode;
  footer?: ReactNode;
  /** Element focused on open; defaults to the first focusable. */
  initialFocusRef?: RefObject<HTMLElement | null>;
  /** While true, Escape and scrim clicks are ignored (an action is running). */
  busy?: boolean;
  width?: 'sm' | 'md' | 'lg';
}

/**
 * Modal glass dialog: scrim, focus moved in and restored on close, Tab kept
 * inside, Escape to dismiss.
 */
export function Dialog({ open, onClose, title, description, children, footer, initialFocusRef, busy = false, width = 'md' }: DialogProps) {
  const panelRef = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const descId = useId();

  useEffect(() => {
    if (!open) return;
    const previous = document.activeElement as HTMLElement | null;
    const frame = requestAnimationFrame(() => {
      const target = initialFocusRef?.current ?? panelRef.current?.querySelector<HTMLElement>(FOCUSABLE);
      target?.focus();
    });
    return () => {
      cancelAnimationFrame(frame);
      previous?.focus?.();
    };
  }, [open, initialFocusRef]);

  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === 'Escape' && !busy) {
      event.stopPropagation();
      onClose();
      return;
    }
    if (event.key !== 'Tab' || !panelRef.current) return;
    const items = Array.from(panelRef.current.querySelectorAll<HTMLElement>(FOCUSABLE));
    const first = items[0];
    const last = items[items.length - 1];
    if (!first || !last) return;
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  };

  return (
    <Portal>
      <AnimatePresence>
        {open && (
          <motion.div
            className="fixed inset-0 z-50 flex items-center justify-center p-6"
            style={{ background: 'var(--scrim)' }}
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={fadeTween}
            onMouseDown={(event) => {
              if (event.target === event.currentTarget && !busy) onClose();
            }}
          >
            <motion.div
              ref={panelRef}
              role="dialog"
              aria-modal="true"
              aria-labelledby={titleId}
              aria-describedby={description !== undefined ? descId : undefined}
              variants={dialog}
              initial="hidden"
              animate="show"
              exit="exit"
              onKeyDown={onKeyDown}
              className={cn(
                'glass-raised flex max-h-[85vh] w-full flex-col overflow-hidden',
                width === 'sm' && 'max-w-sm',
                width === 'md' && 'max-w-md',
                width === 'lg' && 'max-w-2xl',
              )}
              style={{ borderRadius: 'var(--r-xl)' }}
            >
              <div className="px-6 pt-6">
                <h2 id={titleId} className="font-display text-[18px] font-semibold tracking-tight text-text">
                  {title}
                </h2>
                {description !== undefined && (
                  <div id={descId} className="mt-1.5 text-[13px] leading-relaxed text-muted">
                    {description}
                  </div>
                )}
              </div>
              {children !== undefined && <div className="min-h-0 flex-1 overflow-auto px-6 pt-4">{children}</div>}
              {footer !== undefined && <div className="flex justify-end gap-2 px-6 pb-6 pt-5">{footer}</div>}
              {footer === undefined && <div className="pb-6" />}
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </Portal>
  );
}
