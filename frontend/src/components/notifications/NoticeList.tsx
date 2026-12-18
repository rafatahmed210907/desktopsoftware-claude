import { BellOff } from 'lucide-react';
import { sameDay } from '../../lib/time';
import type { Notice } from '../../stores/notificationStore';
import { EmptyState } from '../ui/Display';
import { NoticeItem } from './NoticeItem';

/** Notices grouped into Today / Earlier, newest first. */
export function NoticeList({ notices, compact = false }: { notices: Notice[]; compact?: boolean }) {
  if (notices.length === 0) {
    return <EmptyState icon={BellOff} title="You're all caught up" description="Cleans, tweaks and other jobs will show up here, with Undo when they can be reversed." />;
  }
  const now = Date.now();
  const today = notices.filter((notice) => sameDay(notice.atMs, now));
  const earlier = notices.filter((notice) => !sameDay(notice.atMs, now));
  return (
    <div className="flex flex-col">
      {[
        { label: 'Today', items: today },
        { label: 'Earlier', items: earlier },
      ]
        .filter((group) => group.items.length > 0)
        .map((group) => (
          <section key={group.label} aria-label={group.label}>
            <p className="label-caps px-1 pb-1 pt-3">{group.label}</p>
            <ul className="flex flex-col divide-y divide-[var(--border)]">
              {group.items.map((notice) => (
                <li key={notice.id} className="relative">
                  {!notice.read && (
                    <span className="absolute -left-1 top-5 h-1.5 w-1.5 rounded-full bg-accent" aria-label="Unread" />
                  )}
                  <NoticeItem notice={notice} compact={compact} />
                </li>
              ))}
            </ul>
          </section>
        ))}
    </div>
  );
}
