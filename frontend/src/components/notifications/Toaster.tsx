import { X } from 'lucide-react';
import { useNotifications, type NoticeTier } from '../../stores/notificationStore';

/** Tier colors: high = blue (administrator and above), medium = yellow, low = green. */
const TIER_STYLE: Record<NoticeTier, { color: string; label: string }> = {
  high: { color: '#60a5fa', label: 'High' },
  medium: { color: 'var(--warn)', label: 'Medium' },
  low: { color: 'var(--good)', label: 'Low' },
};

export function Toaster() {
  const notices = useNotifications((s) => s.notices);
  const dismiss = useNotifications((s) => s.dismiss);

  return (
    <div
      aria-live="polite"
      aria-label="Notifications"
      className="pointer-events-none fixed right-4 top-14 z-[70] flex w-80 flex-col gap-2"
    >
      {notices.map((notice) => {
        const style = TIER_STYLE[notice.tier];
        return (
          <div
            key={notice.id}
            className="panel glass animate-rise-in pointer-events-auto flex items-start gap-3 p-3 pr-2"
            style={{ borderLeft: `2px solid ${style.color}` }}
          >
            <span
              className="mt-1 h-2 w-2 shrink-0 rounded-full"
              style={{ background: style.color, boxShadow: `0 0 8px 0 ${style.color}` }}
              aria-hidden
            />
            <div className="min-w-0 flex-1">
              <p className="text-[13px] font-medium leading-snug">{notice.title}</p>
              {notice.message && (
                <p className="mt-0.5 break-words text-[12px] leading-snug text-muted">
                  {notice.message}
                </p>
              )}
              <p className="mt-1 text-[10px] uppercase tracking-[0.14em]" style={{ color: style.color }}>
                {style.label}
              </p>
            </div>
            <button
              type="button"
              aria-label="Dismiss notification"
              className="rounded p-1 text-faint transition-colors hover:bg-surface-2 hover:text-text"
              onClick={() => dismiss(notice.id)}
            >
              <X size={12} />
            </button>
          </div>
        );
      })}
    </div>
  );
}
