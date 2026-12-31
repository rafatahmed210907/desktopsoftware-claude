import { locale } from '../../lang/say';
import { ArchiveRestore, ChevronDown, FolderOpen, HardDriveDownload, RotateCcw } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { useCallback, useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { formatBytes } from '../../lib/format';
import { springSoft } from '../../lib/motion';
import { formatRelative } from '../../lib/time';
import { notify } from '../../stores/notificationStore';
import type { BackupManifest, RestoreResult } from '../../types/drivers';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { EmptyState } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { AdminBanner } from './AdminBanner';
import { useElevated, useJobProgress } from './hooks';

type Restore = { backup: BackupManifest; infs: string[] | null };

/** Back up every third-party driver; restore whole backups or single drivers. */
export function DriverBackupPage() {
  const elevated = useElevated();
  const progress = useJobProgress(['driverBackup', 'driverRestore']);
  const [backups, setBackups] = useState<BackupManifest[]>([]);
  const [busy, setBusy] = useState(false);
  const [open, setOpen] = useState<string | null>(null);
  const [restore, setRestore] = useState<Restore | null>(null);

  const load = useCallback(() => {
    invoke<BackupManifest[]>('drivers_backups')
      .then(setBackups)
      .catch(() => setBackups([]));
  }, []);
  useEffect(load, [load]);

  const create = async () => {
    setBusy(true);
    try {
      const manifest = await invoke<BackupManifest>('drivers_backup_create');
      notify('low', 'Drivers backed up', `${manifest.drivers.length} drivers, ${formatBytes(manifest.sizeBytes)}.`);
      setOpen(manifest.id);
    } catch (error) {
      notify('high', 'Backup failed', messageOf(error));
    } finally {
      setBusy(false);
      load();
    }
  };

  const runRestore = async ({ backup, infs }: Restore) => {
    setRestore(null);
    setBusy(true);
    try {
      const results = await invoke<RestoreResult[]>('drivers_backup_restore', { backupId: backup.id, infs });
      const ok = results.filter((result) => result.ok).length;
      notify(ok === results.length ? 'low' : 'high', `${ok} of ${results.length} drivers restored`, results.find((result) => !result.ok)?.message);
    } catch (error) {
      notify('high', 'Restore failed', messageOf(error));
    } finally {
      setBusy(false);
    }
  };

  const latest = backups[0];

  return (
    <div className="flex flex-col gap-4">
      {elevated === false && <AdminBanner what="Exporting and installing driver packages uses Windows' pnputil." />}

      <GlassCard liquid>
        <div className="flex flex-wrap items-center gap-5">
          <span className="grid h-16 w-16 place-items-center rounded-[20px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.12)' }}>
            <HardDriveDownload size={28} aria-hidden />
          </span>
          <div className="min-w-0 flex-1">
            <h2 className="text-[20px] font-semibold tracking-tight text-text">{latest ? `Last backup ${formatRelative(latest.createdMs)}` : 'No driver backup yet'}</h2>
            <p className="mt-1 text-[12.5px] text-muted">
              {progress?.message ?? 'Saves a copy of every third-party driver package (graphics, audio, network, chipset…). Restore them after a clean install of Windows or a bad update.'}
            </p>
          </div>
          <div className="flex gap-2">
            <Button icon={FolderOpen} onClick={() => void invoke('drivers_backups_reveal').catch((err) => notify('high', 'Could not open the backup folder', messageOf(err)))}>
              Open folder
            </Button>
            <Button variant="primary" icon={HardDriveDownload} loading={busy} disabled={elevated === false} onClick={() => void create()}>
              Back up now
            </Button>
          </div>
        </div>
      </GlassCard>

      <GlassCard title="Backups" subtitle="Driver updates also make a backup automatically. Backups are never deleted for you.">
        {backups.length === 0 ? (
          <EmptyState icon={ArchiveRestore} title="No backups yet" description="Back up your drivers once so you can always get them back." />
        ) : (
          <ul className="flex flex-col gap-2">
            {backups.map((backup) => {
              const expanded = open === backup.id;
              return (
                <li key={backup.id} className="overflow-hidden rounded-[var(--r-md)]" style={{ background: 'var(--surface-sunken)' }}>
                  <div className="flex flex-wrap items-center gap-3 px-3.5 py-3">
                    <ArchiveRestore size={18} className="shrink-0 text-accent" aria-hidden />
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-[13px] font-semibold text-text">{backup.label}</p>
                      <p className="text-[11.5px] text-muted">
                        {new Date(backup.createdMs).toLocaleString(locale())} · {backup.drivers.length} drivers · {formatBytes(backup.sizeBytes)}
                        {backup.failed.length > 0 && ` · ${backup.failed.length} skipped`}
                      </p>
                    </div>
                    <Button size="sm" icon={RotateCcw} disabled={elevated === false || busy} onClick={() => setRestore({ backup, infs: null })}>
                      Restore all
                    </Button>
                    <button
                      type="button"
                      onClick={() => setOpen(expanded ? null : backup.id)}
                      aria-expanded={expanded}
                      aria-label={expanded ? 'Hide drivers' : 'Show drivers'}
                      className="grid h-8 w-8 place-items-center rounded-full text-faint transition-colors hover:bg-[var(--hover)] hover:text-text"
                    >
                      <motion.span animate={{ rotate: expanded ? 180 : 0 }} transition={springSoft}>
                        <ChevronDown size={15} aria-hidden />
                      </motion.span>
                    </button>
                  </div>
                  <AnimatePresence initial={false}>
                    {expanded && (
                      <motion.ul initial={{ height: 0, opacity: 0 }} animate={{ height: 'auto', opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={springSoft} className="overflow-hidden border-t border-border">
                        {backup.drivers.map((driver) => (
                          <li key={driver.inf} className="flex items-center gap-3 px-3.5 py-2 text-[12px]">
                            <div className="min-w-0 flex-1">
                              <p className="truncate font-medium text-text">{driver.deviceName}</p>
                              <p className="truncate text-muted">
                                {driver.provider} · {driver.version} {driver.date && `· ${driver.date}`} · {driver.inf}
                              </p>
                            </div>
                            <Button size="sm" variant="ghost" disabled={elevated === false || busy} onClick={() => setRestore({ backup, infs: [driver.inf] })}>
                              Restore
                            </Button>
                          </li>
                        ))}
                      </motion.ul>
                    )}
                  </AnimatePresence>
                </li>
              );
            })}
          </ul>
        )}
      </GlassCard>

      <ConfirmDialog
        open={restore !== null}
        title={restore?.infs ? 'Restore this driver?' : `Restore ${restore?.backup.drivers.length ?? 0} drivers?`}
        body="Windows installs the saved driver package on matching devices. Devices may reconnect briefly, and some drivers need a restart."
        confirmLabel="Restore"
        busy={busy}
        onCancel={() => setRestore(null)}
        onConfirm={() => restore && void runRestore(restore)}
      />
    </div>
  );
}
