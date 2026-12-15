import { BrandMark } from '../app-shell/TitleBar';

export function BootLoader() {
  return (
    <div
      role="status"
      aria-live="polite"
      className="relative flex h-full flex-col items-center justify-center gap-6"
      style={{ background: 'var(--glow), var(--bg)' }}
    >
      <div className="starfield" aria-hidden />
      <div className="relative z-10 flex flex-col items-center gap-6">
        <div className="relative flex h-14 w-14 items-center justify-center">
          <div className="absolute inset-0 rounded-2xl border border-border" />
          <div className="absolute inset-0 animate-spin-slow rounded-2xl border-2 border-transparent border-t-accent" />
          <BrandMark size={22} />
        </div>
        <div className="text-center">
          <p className="text-[13px] font-medium uppercase tracking-[0.18em]">All-in-One Utility</p>
          <p className="mt-1.5 text-[13px] text-muted">Starting services…</p>
        </div>
        <div className="h-px w-48 overflow-hidden bg-surface-2">
          <div className="h-full w-1/3 animate-shimmer bg-accent" />
        </div>
      </div>
    </div>
  );
}
