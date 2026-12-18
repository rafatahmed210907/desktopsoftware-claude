import { AnimatePresence, motion } from 'motion/react';
import { cloneElement, useId, useLayoutEffect, useRef, useState } from 'react';
import type { ReactElement } from 'react';
import { Portal } from './Portal';

const DELAY_MS = 450;

type TriggerProps = {
  onMouseEnter?: (event: React.MouseEvent) => void;
  onMouseLeave?: (event: React.MouseEvent) => void;
  onFocus?: (event: React.FocusEvent) => void;
  onBlur?: (event: React.FocusEvent) => void;
  'aria-describedby'?: string;
  ref?: React.Ref<HTMLElement>;
};

/**
 * Small glass tooltip shown after a short hover or on keyboard focus.
 * The child must accept a ref and the standard mouse/focus handlers.
 */
export function Tooltip({ content, children, side = 'top' }: { content: string; children: ReactElement<TriggerProps>; side?: 'top' | 'bottom' | 'right' }) {
  const [open, setOpen] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  const triggerRef = useRef<HTMLElement | null>(null);
  const tipRef = useRef<HTMLDivElement>(null);
  const id = useId();

  const show = () => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setOpen(true), DELAY_MS);
  };
  const hide = () => {
    window.clearTimeout(timer.current);
    setOpen(false);
  };

  useLayoutEffect(() => {
    if (!open || !triggerRef.current || !tipRef.current) return;
    const a = triggerRef.current.getBoundingClientRect();
    const t = tipRef.current.getBoundingClientRect();
    let left = a.left + a.width / 2 - t.width / 2;
    let top = side === 'top' ? a.top - t.height - 8 : a.bottom + 8;
    if (side === 'right') {
      left = a.right + 10;
      top = a.top + a.height / 2 - t.height / 2;
    }
    tipRef.current.style.left = `${Math.max(6, Math.min(left, window.innerWidth - t.width - 6))}px`;
    tipRef.current.style.top = `${Math.max(6, top)}px`;
  }, [open, side]);

  const trigger = cloneElement(children, {
    ref: (node: HTMLElement | null) => {
      triggerRef.current = node;
    },
    onMouseEnter: (event: React.MouseEvent) => {
      children.props.onMouseEnter?.(event);
      show();
    },
    onMouseLeave: (event: React.MouseEvent) => {
      children.props.onMouseLeave?.(event);
      hide();
    },
    onFocus: (event: React.FocusEvent) => {
      children.props.onFocus?.(event);
      setOpen(true);
    },
    onBlur: (event: React.FocusEvent) => {
      children.props.onBlur?.(event);
      hide();
    },
    'aria-describedby': open ? id : undefined,
  } as TriggerProps);

  return (
    <>
      {trigger}
      <Portal>
        <AnimatePresence>
          {open && (
            <motion.div
              ref={tipRef}
              id={id}
              role="tooltip"
              initial={{ opacity: 0, scale: 0.96 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0 }}
              transition={{ duration: 0.12 }}
              className="glass-raised pointer-events-none fixed z-[60] px-2.5 py-1.5 text-[11.5px] font-medium text-text"
              style={{ left: -9999, top: -9999, borderRadius: 'var(--r-sm)' }}
            >
              {content}
            </motion.div>
          )}
        </AnimatePresence>
      </Portal>
    </>
  );
}
