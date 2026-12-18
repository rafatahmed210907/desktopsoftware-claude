import { Bell } from 'lucide-react';
import { motion } from 'motion/react';
import { useRef, useState } from 'react';
import { springSnappy } from '../../lib/motion';
import { useNotifications, useUnreadCount } from '../../stores/notificationStore';
import { useUiStore } from '../../stores/uiStore';
import { Button } from '../ui/Button';
import { Popover } from '../ui/Popover';
import { NoticeList } from './NoticeList';

/** Title-bar bell with unread badge; opens the recent-notifications popover. */
export function NotificationCenter() {
  const [open, setOpen] = useState(false);
  const anchorRef = useRef<HTMLButtonElement>(null);
  const unread = useUnreadCount();
  const history = useNotifications((s) => s.history);
  const markAllRead = useNotifications((s) => s.markAllRead);
  const clear = useNotifications((s) => s.clear);
  const navigate = useUiStore((s) => s.navigate);

  const close = () => {
    setOpen(false);
    markAllRead();
  };

  return (
    <>
      <button
        ref={anchorRef}
        type="button"
        className="icon-btn relative h-7 w-7"
        aria-label={unread > 0 ? `Notifications, ${unread} unread` : 'Notifications'}
        aria-expanded={open}
        onClick={() => (open ? close() : setOpen(true))}
      >
        <Bell size={15} aria-hidden />
        {unread > 0 && (
          <motion.span
            key={unread}
            initial={{ scale: 0.4 }}
            animate={{ scale: 1 }}
            transition={springSnappy}
            className="absolute -right-0.5 -top-0.5 grid h-4 min-w-4 place-items-center rounded-full bg-accent px-1 text-[9.5px] font-bold text-on-accent"
            aria-hidden
          >
            {unread > 9 ? '9+' : unread}
          </motion.span>
        )}
      </button>
      <Popover open={open} onClose={close} anchorRef={anchorRef} label="Notifications" className="w-[380px]">
        <div className="flex items-center justify-between px-4 pb-1 pt-3.5">
          <h2 className="text-[14px] font-semibold text-text">Notifications</h2>
          <div className="flex gap-1">
            <Button size="sm" variant="ghost" onClick={markAllRead} disabled={unread === 0}>
              Mark read
            </Button>
            <Button size="sm" variant="ghost" onClick={clear} disabled={history.length === 0}>
              Clear
            </Button>
          </div>
        </div>
        <div className="max-h-[420px] overflow-y-auto px-4">
          <NoticeList notices={history.slice(0, 20)} compact />
        </div>
        <div className="border-t border-border px-4 py-2.5">
          <Button
            size="sm"
            variant="ghost"
            className="w-full"
            onClick={() => {
              close();
              navigate('notifications');
            }}
          >
            View all notifications
          </Button>
        </div>
      </Popover>
    </>
  );
}
