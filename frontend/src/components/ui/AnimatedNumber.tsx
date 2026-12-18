import { motion, useSpring, useTransform } from 'motion/react';
import { useEffect } from 'react';

/**
 * Number that glides to its new value instead of jumping (dashboard
 * counters). Rendered from a motion value, so it costs no React renders.
 */
export function AnimatedNumber({ value, format = (v) => Math.round(v).toString(), className }: { value: number; format?: (value: number) => string; className?: string }) {
  const spring = useSpring(value, { stiffness: 140, damping: 24, mass: 0.8 });
  useEffect(() => {
    spring.set(value);
  }, [spring, value]);
  const text = useTransform(spring, (current) => format(current));
  return <motion.span className={className}>{text}</motion.span>;
}
