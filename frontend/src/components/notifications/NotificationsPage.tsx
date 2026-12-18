import { CheckCheck, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useNotifications } from '../../stores/notificationStore';
import { Button } from '../ui/Button';
import { GlassCard } from '../ui/GlassCard';
import { SegmentedControl } from '../ui/SegmentedControl';
import { NoticeList } from './NoticeList';

type Filter = 'all' | 'jobs' | 'problems';

/** Full notification history with filters. Opening it marks everything read. */
export function NotificationsPage() {
  const history = useNotifications((s) => s.history);
  const markAllRead = useNotifications((s) => s.markAllRead);
  const clear = useNotifications((s) => s.clear);
  const [filter, setFilter] = useState<Filter>('all');

  useEffect(() => {
    markAllRead();
  }, [markAllRead]);

  const shown = history.filter((notice) =>
    filter === 'jobs' ? notice.jobId !== undefined : filter === 'problems' ? notice.tone === 'bad' || notice.tone === 'warn' : true,
  );

  return (
    <GlassCard
      title="History"
      subtitle={`${history.length} notification${history.length === 1 ? '' : 's'} · kept on this PC`}
      actions={
        <>
          <SegmentedControl
            label="Filter notifications"
            size="sm"
            value={filter}
            onChange={setFilter}
            options={[
              { value: 'all', label: 'All' },
              { value: 'jobs', label: 'Jobs' },
              { value: 'problems', label: 'Problems' },
            ]}
          />
          <Button size="sm" variant="ghost" icon={CheckCheck} onClick={markAllRead}>
            Mark read
          </Button>
          <Button size="sm" variant="ghost" icon={Trash2} onClick={clear} disabled={history.length === 0}>
            Clear
          </Button>
        </>
      }
    >
      <NoticeList notices={shown} />
    </GlassCard>
  );
}
