import { RotateCcw } from 'lucide-react';

interface BootLoaderProps {
  /** Set when every boot attempt failed. */
  error?: string | null;
  onRetry?: () => void;
}

/** Startup splash. Turns into an error with Retry if the backend never answers. */
export function BootLoader({ error, onRetry }: BootLoaderProps) {
  return (
    <div role="status" aria-live="polite" className="relative flex h-full flex-col items-center justify-center gap-6">
      <div className="app-backdrop" aria-hidden />
      <div className="relative z-10 flex flex-col items-center gap-5">
        <img src="/app-icon.png" alt="" width={72} height={72} className="animate-rise-in" style={{ filter: 'drop-shadow(0 10px 30px rgb(var(--accent-rgb) / 0.4))' }} />
        <div className="text-center">
          <p className="text-[13px] font-semibold uppercase tracking-[0.18em] text-text">All-in-One Utility</p>
          <p className="mt-1.5 text-[13px] text-muted">{error ? "Couldn't finish starting." : 'Starting services…'}</p>
        </div>
        {error ? (
          <div className="flex max-w-sm flex-col items-center gap-3 text-center">
            <p className="text-[12px] text-faint">{error}</p>
            <button type="button" className="btn-primary inline-flex items-center gap-2" onClick={onRetry}>
              <RotateCcw size={14} aria-hidden /> Try again
            </button>
          </div>
        ) : (
          <div className="h-1 w-40 overflow-hidden rounded-full" style={{ background: 'var(--track)' }}>
            <div className="h-full w-1/3 animate-shimmer rounded-full bg-accent" />
          </div>
        )}
      </div>
    </div>
  );
}
