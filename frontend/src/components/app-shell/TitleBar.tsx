import { useEffect, useState } from 'react';

function useClock(): string {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(timer);
  }, []);
  return now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
}

/** Geometric mint mark: a square inside a thin square outline. */
export function BrandMark({ size = 18 }: { size?: number }) {
  return (
    <span className="relative inline-block shrink-0" style={{ width: size, height: size }} aria-hidden>
      <span className="absolute inset-0 rounded-[4px] border border-accent/60" />
      <span className="absolute rounded-[1.5px] bg-accent" style={{ inset: size * 0.28 }} />
    </span>
  );
}

export function TitleBar({ lastCleaned }: { lastCleaned?: string | null }) {
  const time = useClock();
  return (
    <header className="relative z-10 flex h-11 shrink-0 items-center justify-between border-b border-border px-5 text-xs text-muted">
      <div className="flex items-center gap-2.5">
        <BrandMark />
        <span className="text-[13px] font-semibold tracking-tight text-text">All-in-One</span>
        <span className="text-faint">/</span>
        <span className="label-caps">Windows utility</span>
      </div>
      <div className="flex items-center gap-5">
        <span className="numeric text-[11px] text-muted" aria-live="off">
          {time}
        </span>
        <span className="hidden items-center gap-1.5 sm:flex">
          <span className="h-1.5 w-1.5 rounded-full bg-good" aria-hidden />
          live
        </span>
        <span className="hidden md:inline">Last cleaned: {lastCleaned ?? 'never'}</span>
      </div>
    </header>
  );
}
