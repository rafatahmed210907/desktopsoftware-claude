/** First paint while settings and the backend come up. */
export function BootLoader() {
  return (
    <div role="status" aria-live="polite" className="relative flex h-full flex-col items-center justify-center gap-6">
      <div className="app-backdrop" aria-hidden />
      <div className="relative z-10 flex flex-col items-center gap-5">
        <img src="/app-icon.png" alt="" width={72} height={72} className="animate-rise-in" style={{ filter: "drop-shadow(0 10px 30px rgb(var(--accent-rgb) / 0.4))" }} />
        <div className="text-center">
          <p className="text-[13px] font-semibold uppercase tracking-[0.18em] text-text">All-in-One Utility</p>
          <p className="mt-1.5 text-[13px] text-muted">Starting services…</p>
        </div>
        <div className="h-1 w-40 overflow-hidden rounded-full" style={{ background: 'var(--track)' }}>
          <div className="h-full w-1/3 animate-shimmer rounded-full bg-accent" />
        </div>
      </div>
    </div>
  );
}
