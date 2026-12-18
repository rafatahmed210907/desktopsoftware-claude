import { AnimatePresence, motion } from 'motion/react';
import { springSoft } from '../../lib/motion';
import { useNotifications } from '../../stores/notificationStore';
import { TONE_COLOR } from '../ui/tone';
import { NoticeItem } from './NoticeItem';

/**
 * Bottom-right toast stack. Toasts slide in, reflow smoothly as others
 * leave, and running jobs stay until they finish.
 */
export function Toaster() {
  const toasts = useNotifications((s) => s.toasts);
  const history = useNotifications((s) => s.history);
  const dismiss = useNotifications((s) => s.dismissToast);
  const visible = toasts
    .map((id) => history.find((notice) => notice.id === id))
    .filter((notice) => notice !== undefined);

  return (
    <div aria-live="polite" aria-label="Notifications" className="pointer-events-none fixed bottom-5 right-5 z-[65] flex w-[360px] flex-col gap-2.5">
      <AnimatePresence initial={false}>
        {visible.map((notice) => (
          <motion.div
            key={notice.id}
            layout
            initial={{ opacity: 0, x: 40, scale: 0.96 }}
            animate={{ opacity: 1, x: 0, scale: 1 }}
            exit={{ opacity: 0, x: 40, scale: 0.96, transition: { duration: 0.16 } }}
            transition={springSoft}
            className="glass-raised pointer-events-auto relative overflow-hidden"
            role={notice.tone === 'bad' ? 'alert' : 'status'}
          >
            <span className="absolute inset-y-0 left-0 w-[3px]" style={{ background: TONE_COLOR[notice.tone] }} aria-hidden />
            <NoticeItem notice={notice} onDismiss={() => dismiss(notice.id)} />
          </motion.div>
        ))}
      </AnimatePresence>
    </div>
  );
}
