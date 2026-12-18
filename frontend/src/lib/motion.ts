import type { Transition, Variants } from 'motion/react';

/**
 * Shared motion vocabulary. Every animated component pulls its timing from
 * here so the whole app moves with one personality: quick, springy entry,
 * faster exit, nothing that bounces more than once.
 */

/** Snappy spring for small UI: pills, toggles, menu items. */
export const springSnappy: Transition = { type: 'spring', stiffness: 520, damping: 38, mass: 0.7 };

/** Softer spring for larger surfaces: sidebar width, sheets, cards. */
export const springSoft: Transition = { type: 'spring', stiffness: 260, damping: 30, mass: 0.9 };

/** Tween used for opacity-only changes where a spring would feel floaty. */
export const fadeTween: Transition = { duration: 0.18, ease: [0.22, 1, 0.36, 1] };

/** Card/tile entry: fade and rise a few pixels. */
export const fadeRise: Variants = {
  hidden: { opacity: 0, y: 10, scale: 0.985 },
  show: { opacity: 1, y: 0, scale: 1, transition: springSoft },
};

/** Parent that staggers its children's `fadeRise` entries. */
export const staggerChildren: Variants = {
  hidden: {},
  show: { transition: { staggerChildren: 0.045, delayChildren: 0.04 } },
};

/** Page transitions used by the shell's AnimatePresence. */
export const page: Variants = {
  initial: { opacity: 0, y: 12, filter: 'blur(6px)' },
  enter: { opacity: 1, y: 0, filter: 'blur(0px)', transition: { ...springSoft, opacity: fadeTween, filter: fadeTween } },
  exit: { opacity: 0, y: -6, filter: 'blur(4px)', transition: { duration: 0.12, ease: [0.65, 0, 0.35, 1] } },
};

/** Popovers and menus scale out of their anchor. */
export const popover: Variants = {
  hidden: { opacity: 0, scale: 0.96, y: -4 },
  show: { opacity: 1, scale: 1, y: 0, transition: springSnappy },
  exit: { opacity: 0, scale: 0.97, transition: { duration: 0.1 } },
};

/** Dialogs rise from slightly below center. */
export const dialog: Variants = {
  hidden: { opacity: 0, scale: 0.95, y: 12 },
  show: { opacity: 1, scale: 1, y: 0, transition: springSoft },
  exit: { opacity: 0, scale: 0.97, y: 6, transition: { duration: 0.14 } },
};

export type MotionLevel = 'full' | 'reduced' | 'off';

/**
 * Maps the app's motion level onto MotionConfig's `reducedMotion`:
 * "full" still honors the OS preference, the others force reduction.
 */
export function reducedMotionFor(level: MotionLevel): 'user' | 'always' {
  return level === 'full' ? 'user' : 'always';
}
