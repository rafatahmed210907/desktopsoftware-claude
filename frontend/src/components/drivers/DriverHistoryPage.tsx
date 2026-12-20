import { ArchiveRestore, Download, Gamepad2, History, RotateCcw, Undo2, Wrench } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { formatRelative } from '../../lib/time';
import { notify } from '../../stores/notificationStore';
import type { HistoryEntry, HistoryKind } from '../../types/drivers';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { Badge, EmptyState } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { useElevated } from './hooks';

const KIND: Record<HistoryKind, { label: string; icon: typeof Download }> = {
  install: { label: 'Driver update', icon: Download },
  backup: { label: 'Backup', icon: ArchiveRestore },
  restore: { label: 'Restore', icon: RotateCcw },
  rollback: { label: 'Rollback', icon: Undo2 },
  component: { label: 'Game component', icon: Gamepad2 },
  fix: { label: 'Fix', icon: Wrench },
};

/** Everything Driver Booster changed, newest first, with rollback for updates. */
export function DriverHistoryPage() {
  const elevated = useElevated();
  const [entries, setEntries] = useState<HistoryEntry[]>([]);
  const [confirm, setConfirm] = useState<HistoryEntry | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(() => {
    invoke<HistoryEntry[]>('drivers_history')
      .then(setEntries)
      .catch(() => setEntries([]));
  }, []);
  useEffect(load, [load]);

  const rollback = async (entry: HistoryEntry) => {
    setConfirm(null);
    setBusy(true);
    try {
      const message = await invoke<string>('drivers_rollback', { entryId: entry.id });
      notify('low', `Rolled back ${entry.title}`, message);
    } catch (error) {
      notify('high', 'Rollback failed', String(error));
    } finally {
      setBusy(false);
      load();
    }
  };

  return (
    <GlassCard title="History" subtitle="Driver updates keep a backup of the previous driver, so you can roll them back here.">
      {entries.length === 0 ? (
        <EmptyState icon={History} title="Nothing yet" description="Driver updates, backups, restores and fixes will be listed here." />
      ) : (
        <ol className="relative flex flex-col gap-2">
          {entries.map((entry) => {
            const kind = KIND[entry.kind];
            const Icon = kind.icon;
            const canRollback = entry.kind === 'install' && entry.ok && entry.backupId !== null && entry.oldInf !== null && !entry.rolledBack;
            return (
              <li key={entry.id} className="flex flex-wrap items-center gap-3 rounded-[var(--r-md)] px-3.5 py-3" style={{ background: 'var(--surface-sunken)' }}>
                <span className="grid h-9 w-9 shrink-0 place-items-center rounded-[10px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.1)' }}>
                  <Icon size={16} aria-hidden />
                </span>
                <div className="min-w-0 flex-1">
                  <p className="truncate text-[13px] font-semibold text-text">{entry.title}</p>
                  <p className="truncate text-[11.5px] text-muted">
                    {kind.label} · {formatRelative(entry.atMs)}
                    {entry.oldVersion && entry.newVersion && ` · ${entry.oldVersion} → ${entry.newVersion}`}
                  </p>
                  {entry.detail && <p className="mt-0.5 line-clamp-2 text-[11.5px] text-faint">{entry.detail}</p>}
                </div>
                {entry.rolledBack ? <Badge tone="neutral">Rolled back</Badge> : <Badge tone={entry.ok ? 'good' : 'bad'}>{entry.ok ? 'Done' : 'Failed'}</Badge>}
                {canRollback && (
                  <Button size="sm" icon={Undo2} disabled={elevated === false || busy} onClick={() => setConfirm(entry)}>
                    Roll back
                  </Button>
                )}
              </li>
            );
          })}
        </ol>
      )}
      <ConfirmDialog
        open={confirm !== null}
        title={`Roll back ${confirm?.title ?? ''}?`}
        body={`Reinstalls the previous driver${confirm?.oldVersion ? ` (${confirm.oldVersion})` : ''} from its backup and removes the newer one. The device may reconnect briefly.`}
        confirmLabel="Roll back"
        busy={busy}
        onCancel={() => setConfirm(null)}
        onConfirm={() => confirm && void rollback(confirm)}
      />
    </GlassCard>
  );
}
