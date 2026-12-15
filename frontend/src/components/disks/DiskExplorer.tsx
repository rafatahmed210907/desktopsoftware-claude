import {
  ChevronDown,
  ChevronRight,
  File as FileIcon,
  Folder,
  FolderOpen,
  HardDrive,
  Loader2,
  RefreshCw,
  Trash2,
  X,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { invoke } from '../../lib/bridge';
import { onBackendEvent } from '../../lib/events';
import { formatBytes } from '../../lib/format';
import { notify } from '../../stores/notificationStore';
import type { DiskInfo } from '../../types/metrics';
import { ConfirmDialog } from '../common/ConfirmDialog';

export interface ScanEntry {
  name: string;
  path: string;
  isDir: boolean;
  sizeBytes: number;
  files: number;
  folders: number;
  modifiedMs: number | null;
}

interface ScanResult {
  root: string;
  entries: ScanEntry[];
  totalSize: number;
  totalFiles: number;
  totalFolders: number;
  skipped: number;
  elapsedMs: number;
}

interface ScanProgress {
  path: string;
  files: number;
  folders: number;
  bytes: number;
}

type SortKey = 'size' | 'name' | 'files' | 'modified';

const PROGRESS_EVENT = 'scan://progress';

const TREEMAP_COLORS = [
  'var(--accent)',
  '#3fb6c9',
  '#9d7bff',
  '#f5c451',
  '#fb7185',
  '#4fd1a1',
  '#e8a33d',
  '#67e8f9',
];

function sortedEntries(entries: ScanEntry[], sort: { key: SortKey; dir: 'asc' | 'desc' }): ScanEntry[] {
  const factor = sort.dir === 'asc' ? 1 : -1;
  return [...entries].sort((a, b) => {
    switch (sort.key) {
      case 'name':
        return a.name.localeCompare(b.name) * factor;
      case 'files':
        return (a.files - b.files) * factor;
      case 'modified':
        return ((a.modifiedMs ?? 0) - (b.modifiedMs ?? 0)) * factor;
      case 'size':
      default:
        return (a.sizeBytes - b.sizeBytes) * factor;
    }
  });
}

function SortHeader({
  label,
  active,
  dir,
  onClick,
  align = 'right',
}: {
  label: string;
  active: boolean;
  dir: 'asc' | 'desc';
  onClick: () => void;
  align?: 'left' | 'right';
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={`flex items-center gap-1 text-[11px] uppercase tracking-[0.12em] transition-colors ${
        active ? 'text-accent' : 'text-faint hover:text-muted'
      } ${align === 'right' ? 'justify-end' : 'justify-start'}`}
    >
      {label}
      {active && (dir === 'desc' ? <ChevronDown size={10} /> : <ChevronRight size={10} className="rotate-90" />)}
    </button>
  );
}

export function DiskExplorer({ disks }: { disks: DiskInfo[] }) {
  const drives = useMemo(() => disks.map((disk) => disk.mount), [disks]);
  const [drive, setDrive] = useState<string>('');
  const [rootPath, setRootPath] = useState<string>('');
  const [rootEntries, setRootEntries] = useState<ScanEntry[] | null>(null);
  const [totals, setTotals] = useState<ScanResult | null>(null);
  const [scanning, setScanning] = useState(false);
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [children, setChildren] = useState<Map<string, ScanEntry[]>>(new Map());
  const [loading, setLoading] = useState<Set<string>>(new Set());
  const [error, setError] = useState<string | null>(null);
  const [sort, setSort] = useState<{ key: SortKey; dir: 'asc' | 'desc' }>({ key: 'size', dir: 'desc' });
  const [selected, setSelected] = useState<ScanEntry | null>(null);
  const [pendingDelete, setPendingDelete] = useState<ScanEntry | null>(null);

  // Default to the Windows drive (C:) once disks arrive, not the first mount.
  useEffect(() => {
    if (!drive && drives.length > 0) {
      const systemDrive = drives.find((mount) => /^c:/i.test(mount)) ?? drives[0];
      setDrive(systemDrive ?? '');
    }
  }, [drive, drives]);

  // Stream scan progress from the backend.
  useEffect(() => {
    let cancelled = false;
    let unlisten: UnlistenFn | undefined;
    void onBackendEvent<ScanProgress>(PROGRESS_EVENT, setProgress).then((fn) => {
      if (cancelled) fn();
      else unlisten = fn;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  const runScan = useCallback(async (path: string, mode: 'root' | 'child') => {
    if (!path) return;
    setError(null);
    if (mode === 'root') {
      setRootPath(path);
      setRootEntries(null);
      setTotals(null);
      setExpanded(new Set());
      setChildren(new Map());
      setSelected(null);
      setScanning(true);
      setProgress(null);
      // Instant shallow listing first, then the full size scan refines it.
      try {
        const shallow = await invoke<ScanEntry[]>('scan_shallow', { path });
        setRootEntries((current) => current ?? shallow);
      } catch {
        // The full scan below surfaces the real error.
      }
    } else {
      setLoading((current) => new Set(current).add(path));
      // The last drive scan cached every folder: expanding costs no disk walk.
      try {
        const cached = await invoke<ScanEntry[] | null>('scan_children', { path });
        if (cached) {
          setChildren((current) => new Map(current).set(path, cached));
          setLoading((current) => {
            const next = new Set(current);
            next.delete(path);
            return next;
          });
          return;
        }
      } catch {
        // Fall through to a normal scan.
      }
    }
    try {
      const result = await invoke<ScanResult>('scan_directory', { path });
      if (mode === 'root') {
        setRootEntries(result.entries);
        setTotals(result);
        setScanning(false);
      } else {
        setChildren((current) => new Map(current).set(path, result.entries));
        setLoading((current) => {
          const next = new Set(current);
          next.delete(path);
          return next;
        });
      }
    } catch (err) {
      setError(String(err));
      setScanning(false);
      setLoading((current) => {
        const next = new Set(current);
        next.delete(path);
        return next;
      });
    }
  }, []);

  // Scan the chosen drive on first load / drive change.
  useEffect(() => {
    if (drive) void runScan(drive, 'root');
  }, [drive, runScan]);

  const cancel = () => {
    void invoke('scan_cancel');
  };

  const toggle = (entry: ScanEntry) => {
    if (!entry.isDir) return;
    setExpanded((current) => {
      const next = new Set(current);
      if (next.has(entry.path)) next.delete(entry.path);
      else next.add(entry.path);
      return next;
    });
    if (!children.has(entry.path) && !loading.has(entry.path)) {
      void runScan(entry.path, 'child');
    }
  };

  const setSortKey = (key: SortKey) => {
    setSort((current) =>
      current.key === key ? { key, dir: current.dir === 'desc' ? 'asc' : 'desc' } : { key, dir: key === 'name' ? 'asc' : 'desc' },
    );
  };

  const confirmDelete = async () => {
    if (!pendingDelete) return;
    try {
      await invoke('delete_to_bin', { path: pendingDelete.path });
      notify('medium', 'Moved to the Recycle Bin', pendingDelete.path);
      setPendingDelete(null);
      setSelected(null);
      void runScan(rootPath, 'root');
    } catch (err) {
      setError(String(err));
      notify('high', 'Delete failed', String(err));
      setPendingDelete(null);
    }
  };

  const renderRows = (entries: ScanEntry[], depth: number, parentSize: number): React.ReactNode[] => {
    return sortedEntries(entries, sort).flatMap((entry) => {
      const isExpanded = expanded.has(entry.path);
      const childEntries = children.get(entry.path);
      const isLoading = loading.has(entry.path);
      const percent = parentSize > 0 ? (entry.sizeBytes / parentSize) * 100 : 0;
      const isSelected = selected?.path === entry.path;
      const rows: React.ReactNode[] = [
        <div
          key={entry.path}
          role="row"
          className={`group grid cursor-default items-center gap-2 border-b border-border/30 px-3 py-1.5 text-[13px] transition-colors ${
            isSelected ? 'bg-[rgb(var(--accent-rgb)/0.08)]' : 'hover:bg-surface-2'
          }`}
          style={{ gridTemplateColumns: 'minmax(0,1fr) 92px 64px 64px 64px 96px' }}
          onClick={() => setSelected(entry)}
          onDoubleClick={() => toggle(entry)}
        >
          <div className="flex min-w-0 items-center gap-1.5" style={{ paddingLeft: depth * 14 }}>
            {entry.isDir ? (
              <button
                type="button"
                aria-label={isExpanded ? `Collapse ${entry.name}` : `Expand ${entry.name}`}
                className="flex h-4 w-4 shrink-0 items-center justify-center rounded text-muted hover:text-text"
                onClick={(event) => {
                  event.stopPropagation();
                  toggle(entry);
                }}
              >
                {isLoading ? (
                  <Loader2 size={11} className="animate-spin" />
                ) : isExpanded ? (
                  <ChevronDown size={11} />
                ) : (
                  <ChevronRight size={11} />
                )}
              </button>
            ) : (
              <span className="h-4 w-4 shrink-0" />
            )}
            {entry.isDir ? (
              isExpanded ? (
                <FolderOpen size={13} className="shrink-0 text-accent" aria-hidden />
              ) : (
                <Folder size={13} className="shrink-0 text-muted" aria-hidden />
              )
            ) : (
              <FileIcon size={13} className="shrink-0 text-faint" aria-hidden />
            )}
            <span className="truncate" title={entry.path}>
              {entry.name}
            </span>
          </div>
          <span className="numeric text-right text-[12px]">{formatBytes(entry.sizeBytes)}</span>
          <span className="numeric text-right text-[12px] text-muted">{entry.files.toLocaleString()}</span>
          <span className="numeric text-right text-[12px] text-muted">{entry.folders.toLocaleString()}</span>
          <span className="numeric text-right text-[12px] text-muted">{percent.toFixed(1)}%</span>
          <span className="text-right text-[11px] text-faint">
            {entry.modifiedMs ? new Date(entry.modifiedMs).toLocaleDateString() : '—'}
          </span>
        </div>,
      ];
      if (isExpanded && childEntries) {
        rows.push(...renderRows(childEntries, depth + 1, entry.sizeBytes));
      }
      return rows;
    });
  };

  const treemapTotal = rootEntries?.reduce((sum, entry) => sum + entry.sizeBytes, 0) ?? 0;

  return (
    <section className="panel glass flex flex-col overflow-hidden" aria-label="Disk space explorer">
      {/* Toolbar */}
      <div className="flex flex-wrap items-center gap-2 border-b border-border px-3 py-2.5">
        <HardDrive size={14} className="text-muted" aria-hidden />
        <select
          value={drive}
          onChange={(event) => setDrive(event.target.value)}
          aria-label="Drive to explore"
          className="rounded-md border border-border bg-surface px-2 py-1 text-[13px] text-text outline-none focus-visible:ring-2 focus-visible:ring-accent"
        >
          {drives.map((mount) => (
            <option key={mount} value={mount}>
              {mount}
            </option>
          ))}
        </select>

        <nav aria-label="Current path" className="flex min-w-0 items-center gap-1 text-[12px] text-muted">
          {rootPath.split('\\').filter(Boolean).map((segment, index, all) => {
            const path = all.slice(0, index + 1).join('\\') + '\\';
            const last = index === all.length - 1;
            return (
              <span key={path} className="flex items-center gap-1">
                {!last && (
                  <button
                    type="button"
                    className="truncate rounded px-1 hover:text-text"
                    onClick={() => void runScan(path, 'root')}
                  >
                    {segment}
                  </button>
                )}
                {last && <span className="truncate text-text">{segment}</span>}
                {!last && <ChevronRight size={9} className="text-faint" aria-hidden />}
              </span>
            );
          })}
        </nav>

        <div className="ml-auto flex items-center gap-1.5">
          {scanning ? (
            <button type="button" className="btn-ghost" onClick={cancel}>
              <X size={12} aria-hidden /> Cancel
            </button>
          ) : (
            <button type="button" className="btn-ghost" onClick={() => void runScan(rootPath, 'root')}>
              <RefreshCw size={12} aria-hidden /> Rescan
            </button>
          )}
          <button
            type="button"
            className="btn-ghost"
            disabled={!selected}
            onClick={() => selected && void invoke('reveal_path', { path: selected.path })}
          >
            Reveal
          </button>
          <button
            type="button"
            className="btn-ghost text-[color:var(--bad)] disabled:opacity-40"
            disabled={!selected}
            onClick={() => selected && setPendingDelete(selected)}
          >
            <Trash2 size={12} aria-hidden /> Delete
          </button>
        </div>
      </div>

      {/* Progress */}
      {scanning && (
        <div className="border-b border-border px-3 py-2" role="status" aria-live="polite">
          <div className="flex items-center justify-between text-[12px] text-muted">
            <span className="flex items-center gap-2">
              <Loader2 size={12} className="animate-spin" aria-hidden />
              Scanning {rootPath}…
            </span>
            <span className="numeric">
              {progress ? `${progress.files.toLocaleString()} files · ${formatBytes(progress.bytes)}` : 'starting…'}
            </span>
          </div>
          <div className="mt-1.5 h-0.5 overflow-hidden rounded-full bg-surface-2">
            <div className="h-full w-1/3 animate-shimmer bg-accent" />
          </div>
        </div>
      )}

      {error && (
        <div role="alert" className="border-b border-border px-3 py-2 text-[12px]" style={{ color: 'var(--bad)' }}>
          {error}
        </div>
      )}

      {/* Treemap strip */}
      {rootEntries && rootEntries.length > 0 && (
        <div className="flex h-14 gap-px overflow-hidden border-b border-border px-3 py-2" aria-hidden>
          {rootEntries.slice(0, 12).map((entry, index) => {
            const share = treemapTotal > 0 ? entry.sizeBytes / treemapTotal : 0;
            if (share <= 0.005) return null;
            return (
              <div
                key={entry.path}
                title={`${entry.name} · ${formatBytes(entry.sizeBytes)}`}
                className="flex min-w-1 items-end overflow-hidden rounded-[3px] px-1.5 pb-1 transition-opacity hover:opacity-80"
                style={{
                  flexGrow: share,
                  flexBasis: 0,
                  background: TREEMAP_COLORS[index % TREEMAP_COLORS.length],
                  opacity: 0.85,
                }}
              >
                {share > 0.06 && (
                  <span className="truncate text-[10px] font-medium text-[#04120a]">{entry.name}</span>
                )}
              </div>
            );
          })}
        </div>
      )}

      {/* Table header */}
      <div
        className="grid items-center gap-2 border-b border-border bg-[rgb(255_255_255_/_0.015)] px-3 py-1.5"
        style={{ gridTemplateColumns: 'minmax(0,1fr) 92px 64px 64px 64px 96px' }}
      >
        <SortHeader label="Name" active={sort.key === 'name'} dir={sort.dir} onClick={() => setSortKey('name')} align="left" />
        <SortHeader label="Size" active={sort.key === 'size'} dir={sort.dir} onClick={() => setSortKey('size')} />
        <SortHeader label="Files" active={sort.key === 'files'} dir={sort.dir} onClick={() => setSortKey('files')} />
        <span className="text-right text-[11px] uppercase tracking-[0.12em] text-faint">Folders</span>
        <span className="text-right text-[11px] uppercase tracking-[0.12em] text-faint">% parent</span>
        <SortHeader label="Modified" active={sort.key === 'modified'} dir={sort.dir} onClick={() => setSortKey('modified')} />
      </div>

      {/* Tree */}
      <div className="min-h-64 flex-1 overflow-auto" role="treegrid" aria-label="Directory contents">
        {rootEntries === null && !scanning && (
          <p className="p-4 text-[13px] text-muted">Pick a drive to start scanning.</p>
        )}
        {scanning && rootEntries === null && (
          <div className="flex flex-col gap-2 p-4" aria-hidden>
            {[92, 74, 61, 48, 35].map((width) => (
              <div
                key={width}
                className="h-4 animate-pulse rounded bg-surface-2"
                style={{ width: `${width}%` }}
              />
            ))}
          </div>
        )}
        {rootEntries && renderRows(rootEntries, 0, totals?.totalSize ?? treemapTotal)}
        {rootEntries?.length === 0 && (
          <p className="p-4 text-[13px] text-muted">This folder is empty.</p>
        )}
      </div>

      {/* Footer */}
      {totals && (
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border px-3 py-1.5 text-[11px] text-faint">
          <span className="numeric">
            {formatBytes(totals.totalSize)} · {totals.totalFiles.toLocaleString()} files ·{' '}
            {totals.totalFolders.toLocaleString()} folders
            {totals.skipped > 0 ? ` · ${totals.skipped.toLocaleString()} skipped` : ''}
          </span>
          <span className="numeric">scan took {totals.elapsedMs.toLocaleString()} ms</span>
        </div>
      )}

      <ConfirmDialog
        open={pendingDelete !== null}
        title={`Delete ${pendingDelete?.name ?? ''}?`}
        tone="danger"
        confirmLabel="Move to Recycle Bin"
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => void confirmDelete()}
        body={
          pendingDelete && (
            <div className="flex flex-col gap-2">
              <p>
                <span className="font-mono text-[12px]">{pendingDelete.path}</span>
              </p>
              <p>
                {pendingDelete.isDir
                  ? `The folder and everything inside it (${formatBytes(pendingDelete.sizeBytes)})`
                  : formatBytes(pendingDelete.sizeBytes)}{' '}
                will be moved to the Recycle Bin. You can restore it from there.
              </p>
            </div>
          )
        }
      />
    </section>
  );
}
