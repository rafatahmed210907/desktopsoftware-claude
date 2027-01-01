import { motion } from 'motion/react';
import { useId } from 'react';
import type { ComponentType } from 'react';
import { cn } from '../../lib/cn';
import { springSnappy } from '../../lib/motion';

export interface SegmentOption<T extends string | number> {
  value: T;
  label: string;
  icon?: ComponentType<{ size?: number; 'aria-hidden'?: boolean }>;
}

/**
 * Pill segmented control whose highlighted thumb glides between options
 * (shared layoutId). Behaves as a radiogroup for assistive tech: one Tab
 * stop (the chosen option, or the first), arrow keys choose.
 */
export function SegmentedControl<T extends string | number>({
  options,
  value,
  onChange,
  label,
  size = 'md',
  className,
}: {
  options: SegmentOption<T>[];
  value: T | undefined;
  onChange: (value: T) => void;
  label: string;
  size?: 'sm' | 'md';
  className?: string;
}) {
  const id = useId();
  const chosen = options.findIndex((option) => option.value === value);
  const onKeyDown = (event: React.KeyboardEvent<HTMLElement>) => {
    if (event.key !== 'ArrowRight' && event.key !== 'ArrowLeft') return;
    event.preventDefault();
    const forward = event.key === 'ArrowRight';
    // Nothing chosen yet: Right takes the first option, Left the last.
    const from = chosen >= 0 ? chosen : forward ? -1 : options.length;
    const index = (from + (forward ? 1 : -1) + options.length) % options.length;
    const next = options[index];
    if (!next) return;
    event.currentTarget.querySelectorAll<HTMLElement>('[role="radio"]')[index]?.focus();
    onChange(next.value);
  };
  return (
    <div role="radiogroup" aria-label={label} onKeyDown={onKeyDown} className={cn('glass-pill isolate inline-flex p-[3px]', className)}>
      {options.map((option, index) => {
        const selected = option.value === value;
        const Icon = option.icon;
        return (
          <button
            key={String(option.value)}
            type="button"
            role="radio"
            aria-checked={selected}
            tabIndex={index === Math.max(chosen, 0) ? 0 : -1}
            onClick={() => onChange(option.value)}
            className={cn(
              'relative inline-flex items-center gap-1.5 rounded-full font-medium transition-colors',
              size === 'sm' ? 'h-6 px-2.5 text-[11.5px]' : 'h-7 px-3 text-[12.5px]',
              selected ? 'text-text' : 'text-muted hover:text-text',
            )}
          >
            {selected && (
              <motion.span
                layoutId={`segment-${id}`}
                transition={springSnappy}
                className="absolute inset-0 rounded-full"
                style={{ background: 'var(--surface-2)', boxShadow: 'var(--elev-1)', border: '1px solid var(--glass-border)' }}
                aria-hidden
              />
            )}
            <span className="relative z-10 inline-flex items-center gap-1.5">
              {Icon && <Icon size={13} aria-hidden />}
              {option.label}
            </span>
          </button>
        );
      })}
    </div>
  );
}
