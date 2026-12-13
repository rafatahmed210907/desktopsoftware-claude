export function BootLoader() {
  return (
    <div
      role="status"
      aria-live="polite"
      className="flex h-full flex-col items-center justify-center gap-6"
      style={{ background: 'var(--glow), var(--bg)' }}
    >
      <div className="relative h-14 w-14">
        <div className="absolute inset-0 rounded-2xl border border-border" />
        <div className="absolute inset-0 animate-spin-slow rounded-2xl border-2 border-transparent border-t-accent" />
      </div>
      <div className="text-center">
        <p className="font-semibold tracking-wide">Windows All-in-One Utility</p>
        <p className="mt-1 text-sm text-muted">Starting services…</p>
      </div>
      <div className="h-1 w-48 overflow-hidden rounded-full bg-surface-2">
        <div className="h-full w-1/3 animate-shimmer bg-accent" />
      </div>
    </div>
  );
}
