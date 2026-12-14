import { useEffect, useState } from 'react';

function useClock(): string {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(timer);
  }, []);
  return now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
}

export function TitleBar({ lastCleaned }: { lastCleaned?: string | null }) {
  const time = useClock();
  return (
    <header className="flex h-10 shrink-0 items-center justify-between border-b border-border px-4 text-xs text-muted">
      <span className="font-medium text-text">Windows All-in-One Utility</span>
      <div className="flex items-center gap-4">
        <span className="numeric" aria-live="off">{time}</span>
        <span>Last cleaned: {lastCleaned ?? 'never'}</span>
      </div>
    </header>
  );
}
