/** Mint switch used across settings, startup and effect rows. */
export function Switch({
  checked,
  disabled,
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
      className="relative h-5 w-9 shrink-0 rounded-full p-0.5 transition-colors duration-150 disabled:opacity-40"
      style={{ background: checked ? 'var(--accent)' : 'var(--surface-2)' }}
    >
      <span
        className={`block h-4 w-4 rounded-full transition-transform duration-150 ${
          checked
            ? 'translate-x-4 bg-[var(--on-accent)]'
            : 'translate-x-0 border border-border bg-white/85'
        }`}
      />
    </button>
  );
}
