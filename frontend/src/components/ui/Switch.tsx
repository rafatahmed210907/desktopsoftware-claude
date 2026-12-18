import { motion } from 'motion/react';
import { springSnappy } from '../../lib/motion';

/** Accent switch with a springy thumb. */
export function Switch({
  checked,
  disabled = false,
  label,
  onChange,
}: {
  checked: boolean;
  disabled?: boolean;
  label: string;
  onChange: () => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={onChange}
      className="relative flex h-[22px] w-[38px] shrink-0 items-center rounded-full p-[2px] transition-colors duration-200 disabled:opacity-40"
      style={{
        background: checked ? 'var(--accent)' : 'var(--track)',
        boxShadow: checked ? '0 0 12px -3px rgb(var(--accent-rgb) / 0.6)' : 'inset 0 0 0 1px var(--border)',
        justifyContent: checked ? 'flex-end' : 'flex-start',
      }}
    >
      <motion.span
        layout
        transition={springSnappy}
        className="block h-[18px] w-[18px] rounded-full"
        style={{ background: 'var(--surface-2)', boxShadow: 'var(--elev-1)' }}
      />
    </button>
  );
}
