import { AlertTriangle, CheckCircle2, Info, Loader2, Undo2, X, XCircle } from 'lucide-react';
import { useState } from 'react';
import { cn } from '../../lib/cn';
import { formatRelative } from '../../lib/time';
import { performUndo } from '../../lib/undo';
import type { Notice } from '../../stores/notificationStore';
import { Button } from '../ui/Button';
import { ProgressBar } from '../ui/Display';
import { TONE_COLOR } from '../ui/tone';

function NoticeIcon({ notice }: { notice: Notice }) {
  const color = TONE_COLOR[notice.tone];
  const Icon = notice.running
    ? Loader2
    : notice.tone === 'good'
      ? CheckCircle2
      : notice.tone === 'bad'
        ? XCircle
        : notice.tone === 'warn'
          ? AlertTriangle
          : Info;
  return (
    <span
      className="grid h-8 w-8 shrink-0 place-items-center rounded-xl"
      style={{ background: `color-mix(in srgb, ${color} 14%, transparent)`, color }}
      aria-hidden
    >
      <Icon size={16} className={notice.running ? 'animate-spin-slow' : ''} />
    </span>
  );
}

/**
 * One notification: icon, title, message, live progress for running jobs,
 * and an Undo button when the job can be reversed. Shared by toasts, the
 * bell popover and the Notifications page.
 */
export function NoticeItem({
  notice,
  onDismiss,
  compact = false,
}: {
  notice: Notice;
  onDismiss?: () => void;
  compact?: boolean;
}) {
  const [undoing, setUndoing] = useState(false);
  const undo = notice.undo;
  const canUndo = undo !== undefined && !notice.undone && !notice.running;

  return (
    <div className={cn('flex items-start gap-3', compact ? 'py-2.5' : 'p-3.5')}>
      <NoticeIcon notice={notice} />
      <div className="min-w-0 flex-1">
        <div className="flex items-baseline justify-between gap-2">
          <p className="truncate text-[13px] font-semibold text-text">{notice.title}</p>
          {compact && <span className="shrink-0 text-[11px] text-faint">{formatRelative(notice.atMs)}</span>}
        </div>
        {notice.message && <p className="selectable mt-0.5 break-words text-[12px] leading-snug text-muted">{notice.message}</p>}
        {notice.running && (
          <div className="mt-2">
            <ProgressBar value={notice.percent ?? null} tone="accent" label={`${notice.title} progress`} />
          </div>
        )}
        {(canUndo || notice.undone) && (
          <div className="mt-2 flex items-center gap-2">
            {canUndo && (
              <Button
                size="sm"
                variant="secondary"
                icon={Undo2}
                loading={undoing}
                onClick={() => {
                  setUndoing(true);
                  void performUndo(notice.id, undo).finally(() => setUndoing(false));
                }}
              >
                Undo
              </Button>
            )}
            {notice.undone && <span className="text-[11.5px] text-faint">Undone</span>}
          </div>
        )}
      </div>
      {onDismiss && (
        <button type="button" aria-label="Dismiss notification" className="icon-btn h-6 w-6 shrink-0" onClick={onDismiss}>
          <X size={13} aria-hidden />
        </button>
      )}
    </div>
  );
}
