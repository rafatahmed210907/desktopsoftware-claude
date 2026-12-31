import { locale } from '../../lang/say';
import { ArchiveRestore, Search, ShieldCheck, Trash2 } from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { formatBytes } from '../../lib/format';
import { formatRelative } from '../../lib/time';
import { useUndoCount } from '../../lib/undo';
import { notify } from '../../stores/notificationStore';
import type { QuarantineEntry } from '../../types/maintenance';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { EmptyState, Skeleton } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { VirtualList } from '../ui/VirtualList';

const RETENTION_DAYS = 30;
const DAY_MS = 86_400_000;

function nameOf(path: string): string {
  return path.split('\\').pop() ?? path;
}

/**
 * Everything the cleaner removed, restorable to its original place until it
 * expires after 30 days. Deleting from here is the only permanent step, so
 * it always confirms.
 */
export function QuarantinePage() {
  const [entries, setEntries] = useState<QuarantineEntry[] | null>(null);
  const [query, setQuery] = useState('');
  const [busyId, setBusyId] = useState<string | null>(null);
  const [confirmPurge, setConfirmPurge] = useState(false);
  const [deleting, setDeleting] = useState<QuarantineEntry | null>(null);
  const [working, setWorking] = useState(false);

  const load = useCallback(() => {
    invoke<QuarantineEntry[]>('quarantine_list')
      .then((list) => setEntries([...list].sort((a, b) => b.quarantinedAtMs - a.quarantinedAtMs)))
      .catch((err) => {
        notify('high', 'Could not read the quarantine', messageOf(err));
        setEntries((current) => current ?? []);
      });
  }, []);
  const undone = useUndoCount((counts) => counts.quarantineRestore);
  useEffect(load, [load, undone]);

  const shown = useMemo(
    () => (entries ?? []).filter((entry) => entry.originalPath.toLowerCase().includes(query.toLowerCase())),
    [entries, query],
  );
  const totalBytes = (entries ?? []).reduce((sum, entry) => sum + entry.sizeBytes, 0);

  const restore = async (entry: QuarantineEntry) => {
    setBusyId(entry.id);
    try {
      await invoke('quarantine_restore', { id: entry.id });
      notify('low', 'Restored', entry.originalPath);
      setEntries((current) => current?.filter((item) => item.id !== entry.id) ?? null);
    } catch (err) {
      notify('high', 'Could not restore', messageOf(err));
    } finally {
      setBusyId(null);
    }
  };

  const deleteOne = async () => {
    if (!deleting) return;
    setWorking(true);
    try {
      await invoke('quarantine_delete', { id: deleting.id });
      setEntries((current) => current?.filter((item) => item.id !== deleting.id) ?? null);
      notify('medium', 'Deleted permanently', nameOf(deleting.originalPath));
    } catch (err) {
      notify('high', 'Could not delete', messageOf(err));
    } finally {
      setWorking(false);
      setDeleting(null);
    }
  };

  const purge = async () => {
    setWorking(true);
    try {
      const removed = await invoke<number>('quarantine_purge');
      notify('medium', 'Quarantine emptied', `${removed} item(s) deleted permanently, ${formatBytes(totalBytes)} reclaimed.`);
      setEntries([]);
    } catch (err) {
      notify('high', 'Could not empty quarantine', messageOf(err));
    } finally {
      setWorking(false);
      setConfirmPurge(false);
    }
  };

  return (
    <div className="flex flex-col gap-4">
      <GlassCard
        title={entries ? `${formatBytes(totalBytes)} in quarantine` : 'Quarantine'}
        subtitle={`${(entries?.length ?? 0).toLocaleString(locale())} item${entries?.length === 1 ? '' : 's'} · each is kept ${RETENTION_DAYS} days, then deleted automatically`}
        actions={
          <Button variant="danger" size="sm" icon={Trash2} disabled={!entries || entries.length === 0} onClick={() => setConfirmPurge(true)}>
            Empty quarantine
          </Button>
        }
      >
        <label className="relative block">
          <Search size={14} className="absolute left-3 top-1/2 -translate-y-1/2 text-faint" aria-hidden />
          <input className="field w-full pl-9" placeholder="Search by file name or folder" value={query} onChange={(event) => setQuery(event.target.value)} aria-label="Search quarantine" />
        </label>
      </GlassCard>

      <GlassCard padded={false} className="overflow-hidden">
        {entries === null ? (
          <div className="flex flex-col gap-2 p-5">
            {Array.from({ length: 6 }, (_, i) => (
              <Skeleton key={i} className="h-10 w-full" />
            ))}
          </div>
        ) : shown.length === 0 ? (
          <EmptyState
            icon={ShieldCheck}
            title={entries.length === 0 ? 'Quarantine is empty' : 'Nothing matches'}
            description={entries.length === 0 ? 'Files the cleaner removes land here first, so you can bring them back.' : 'Try a different file or folder name.'}
          />
        ) : (
          <VirtualList
            className="h-[560px] px-2 py-1"
            label="Quarantined files"
            items={shown}
            rowHeight={54}
            getKey={(entry) => entry.id}
            renderRow={(entry) => {
              const daysLeft = Math.max(0, RETENTION_DAYS - Math.floor((Date.now() - entry.quarantinedAtMs) / DAY_MS));
              return (
                <div className="flex h-[50px] items-center gap-3 rounded-[10px] px-3 transition-colors hover:bg-[var(--hover)]">
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[12.5px] font-medium text-text">{nameOf(entry.originalPath)}</p>
                    <p className="selectable truncate text-[11px] text-faint" title={entry.originalPath}>
                      {entry.originalPath}
                    </p>
                  </div>
                  <span className="hidden text-[11px] text-muted sm:block">{formatRelative(entry.quarantinedAtMs)}</span>
                  <span className="w-16 text-right text-[11px] text-faint">{daysLeft} d left</span>
                  <span className="tabular w-16 text-right text-[12.5px] font-semibold text-text">{formatBytes(entry.sizeBytes)}</span>
                  <Button size="sm" variant="secondary" icon={ArchiveRestore} loading={busyId === entry.id} onClick={() => void restore(entry)}>
                    Restore
                  </Button>
                  <button type="button" className="icon-btn h-7 w-7 hover:text-bad" aria-label={`Delete ${nameOf(entry.originalPath)} permanently`} onClick={() => setDeleting(entry)}>
                    <Trash2 size={14} aria-hidden />
                  </button>
                </div>
              );
            }}
          />
        )}
      </GlassCard>

      <ConfirmDialog
        open={confirmPurge}
        tone="danger"
        busy={working}
        title="Empty the quarantine?"
        body={`All ${entries?.length ?? 0} items (${formatBytes(totalBytes)}) will be deleted permanently. This can't be undone.`}
        confirmLabel="Delete permanently"
        onCancel={() => setConfirmPurge(false)}
        onConfirm={() => void purge()}
      />
      <ConfirmDialog
        open={deleting !== null}
        tone="danger"
        busy={working}
        title="Delete this file permanently?"
        body={<span className="selectable">{deleting?.originalPath} will be gone for good. This can't be undone.</span>}
        confirmLabel="Delete permanently"
        onCancel={() => setDeleting(null)}
        onConfirm={() => void deleteOne()}
      />
    </div>
  );
}
