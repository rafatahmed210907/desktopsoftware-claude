import { notify, useNotifications } from '../stores/notificationStore';
import type { JobUndo } from '../types/jobs';
import { invoke } from './bridge';

/**
 * Performs a job's undo (restore quarantined files, revert tweaks) and
 * reports the outcome. Undo is always the safe direction, so it runs
 * without a second confirmation.
 */
export async function performUndo(noticeId: number, undo: JobUndo): Promise<void> {
  const calls =
    undo.kind === 'quarantineRestore'
      ? undo.ids.map((id) => invoke('quarantine_restore', { id }))
      : undo.itemIds.map((itemId) => invoke<boolean>('debloat_revert', { itemId }));
  const results = await Promise.allSettled(calls);
  const failed = results.filter((result) => result.status === 'rejected' || result.value === false).length;
  const total = results.length;
  const what = undo.kind === 'quarantineRestore' ? 'files restored' : 'tweaks reverted';
  useNotifications.getState().markUndone(noticeId);
  if (failed === 0) notify('low', 'Undone', `${total} ${what}.`);
  else notify('high', 'Undo partly failed', `${total - failed} of ${total} ${what}.`);
}
