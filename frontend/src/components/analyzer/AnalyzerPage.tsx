import { locale } from '../../lang/say';
import { ArrowUp, ChevronRight, File as FileIcon, Folder, FolderSearch, LayoutList, Map as MapIcon, RefreshCw, Square } from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf, wasCancelled } from '../../lib/errors';
import { cn } from '../../lib/cn';
import { onBackendEvent } from '../../lib/events';
import { applyToEntries, applyToFiles, mergeListing } from '../../lib/fileChange';
import type { FileChange } from '../../lib/fileChange';
import { runFileScan, stopFileScan } from '../../lib/fileScan';
import { formatBytes } from '../../lib/format';
import { openPath } from '../../lib/links';
import { formatRelative } from '../../lib/time';
import { useInsights } from '../../stores/insightsStore';
import { CATEGORY_COLOR, CATEGORY_LABEL, SCAN_PROGRESS_EVENT } from '../../types/files';
import type { Analysis, FileCategory, KnownFolder, ScanEntry, ScanProgress, ScanResult } from '../../types/files';
import { Treemap } from '../charts/Treemap';
import type { TreemapItem } from '../charts/Treemap';
import { BentoGrid } from '../ui/Bento';
import { Button, IconButton } from '../ui/Button';
import { EmptyState, ProgressBar, Skeleton } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { SegmentedControl } from '../ui/SegmentedControl';
import { VirtualList } from '../ui/VirtualList';
import { useFileMenu } from './useFileMenu';

const EXT_CATEGORY: [RegExp, FileCategory][] = [
  [/\.(mp4|mkv|mov|avi|wmv|webm|m4v|flv|mpe?g|m2ts)$/i, 'video'],
  [/\.(jpe?g|png|gif|bmp|webp|heic|tiff?|raw|cr2|nef|psd|svg|ico)$/i, 'images'],
  [/\.(mp3|flac|wav|aac|ogg|m4a|wma|opus)$/i, 'audio'],
  [/\.(pdf|docx?|xlsx?|pptx?|txt|md|rtf|odt|csv|epub)$/i, 'documents'],
  [/\.(zip|7z|rar|tar|gz|bz2|xz|zst|cab)$/i, 'archives'],
  [/\.(exe|msix?|appx|dll|sys|jar|apk)$/i, 'programs'],
  [/\.(iso|img|vhdx?|vmdk|qcow2|wim|esd)$/i, 'diskImages'],
  [/\.(log|tmp|etl|dmp|evtx|dat|db|cache|bak|old)$/i, 'system'],
];

function categoryOf(name: string): FileCategory {
  return EXT_CATEGORY.find(([pattern]) => pattern.test(name))?.[1] ?? 'other';
}

function isDriveRoot(path: string): boolean {
  return /^[a-z]:\\?$/i.test(path);
}

function crumbs(root: string, current: string): { label: string; path: string }[] {
  const base = root.replace(/\\$/, '');
  const rest = current.length > base.length ? current.slice(base.length).replace(/^\\/, '') : '';
  const out = [{ label: isDriveRoot(root) ? root.replace(/\\?$/, '\\') : base.split('\\').pop() ?? base, path: root }];
  let path = base;
  for (const part of rest.split('\\').filter(Boolean)) {
    path = `${path}\\${part}`;
    out.push({ label: part, path });
  }
  return out;
}

type View = 'list' | 'map';

/**
 * Space analyzer: scan a drive or folder, drill through it as a list or a
 * treemap, see what kinds of files dominate and which files are biggest,
 * and act on anything with a Windows-style right-click menu.
 */
export function AnalyzerPage() {
  const disks = useInsights((s) => s.disks);
  const refreshInsights = useInsights((s) => s.refresh);
  const [folders, setFolders] = useState<KnownFolder[]>([]);
  const [root, setRoot] = useState('');
  const [current, setCurrent] = useState('');
  const [listings, setListings] = useState<Map<string, ScanEntry[]>>(new Map());
  const [result, setResult] = useState<ScanResult | null>(null);
  const [analysis, setAnalysis] = useState<Analysis | null>(null);
  const [scanning, setScanning] = useState(false);
  const [analyzing, setAnalyzing] = useState(false);
  /** The folder that is being opened, while its contents load. */
  const [opening, setOpening] = useState<string | null>(null);
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [view, setView] = useState<View>('list');
  const [selected, setSelected] = useState<string | null>(null);
  /** Results of an older scan are ignored. */
  const scanId = useRef(0);
  /** What was renamed or removed since the scan; the shell's copy of it is older. */
  const changed = useRef<FileChange[]>([]);

  useEffect(() => {
    invoke<KnownFolder[]>('known_folders').then(setFolders).catch(() => setFolders([]));
    if (useInsights.getState().disks === null) void refreshInsights();
  }, [refreshInsights]);

  useEffect(() => {
    let stop: (() => void) | undefined;
    let cancelled = false;
    void onBackendEvent<ScanProgress>(SCAN_PROGRESS_EVENT, setProgress).then((fn) => {
      if (cancelled) fn();
      else stop = fn;
    });
    return () => {
      cancelled = true;
      stop?.();
    };
  }, []);

  // Leaving the page stops the scan and lets go of what was found: nobody waits for it any more.
  useEffect(
    () => () => {
      scanId.current += 1;
      stopFileScan();
      void invoke('scan_forget').catch(() => {});
    },
    [],
  );

  const scan = useCallback(async (path: string) => {
    const id = ++scanId.current;
    changed.current = [];
    setRoot(path);
    setCurrent(path);
    setListings(new Map());
    setResult(null);
    setAnalysis(null);
    setSelected(null);
    setError(null);
    setOpening(null);
    setAnalyzing(false);
    setScanning(true);
    setProgress(null);
    try {
      const shallow = await invoke<ScanEntry[]>('scan_shallow', { path });
      if (id === scanId.current) setListings((map) => (map.has(path) ? map : new Map(map).set(path, shallow)));
    } catch {
      // The full scan reports the real error.
    }
    try {
      const scanned = await runFileScan<ScanResult>('scan_directory', { path });
      if (id !== scanId.current) return;
      setResult(scanned);
      setListings((map) => new Map(map).set(path, changed.current.reduce(applyToEntries, scanned.entries)));
      setScanning(false);
      setAnalyzing(true);
      // Second pass for types and largest files; mostly served from the OS
      // file cache the first pass just warmed.
      const analyzed = await runFileScan<Analysis>('analyze_folder', { path, skipSystem: isDriveRoot(path) });
      if (id === scanId.current) setAnalysis({ ...analyzed, largest: changed.current.reduce(applyToFiles, analyzed.largest) });
    } catch (err) {
      if (id === scanId.current && !wasCancelled(err)) setError(messageOf(err));
    } finally {
      if (id === scanId.current) {
        setScanning(false);
        setAnalyzing(false);
      }
    }
  }, []);

  // Start on the Windows drive the first time drives are known.
  useEffect(() => {
    if (root || !disks || disks.length === 0) return;
    const system = disks.find((disk) => /^c:/i.test(disk.mount)) ?? disks[0];
    if (system) void scan(system.mount);
  }, [disks, root, scan]);

  const drill = useCallback(
    async (path: string) => {
      const id = scanId.current;
      setSelected(null);
      setCurrent(path);
      setError(null);
      if (listings.has(path)) return;
      setOpening(path);
      try {
        const cached = await invoke<ScanEntry[] | null>('scan_children', { path });
        // The shell's copy is from the last scan; a new one already has the changes.
        const entries = cached ? changed.current.reduce(applyToEntries, cached) : (await invoke<ScanResult>('scan_directory', { path })).entries;
        if (id !== scanId.current) return;
        setListings((map) => new Map(map).set(path, entries));
      } catch (err) {
        if (id === scanId.current && !wasCancelled(err)) setError(messageOf(err));
      } finally {
        setOpening((folder) => (folder === path ? null : folder));
      }
    },
    [listings],
  );

  /** Shows a rename or removal at once, then checks the open folder again. */
  const applyChange = (change: FileChange) => {
    const id = scanId.current;
    changed.current.push(change);
    setSelected(null);
    setListings((map) => new Map([...map].map(([folder, entries]) => [folder, applyToEntries(entries, change)])));
    setAnalysis((known) => known && { ...known, largest: applyToFiles(known.largest, change) });
    invoke<ScanEntry[]>('scan_shallow', { path: current })
      .then((listed) => {
        if (id !== scanId.current) return;
        setListings((map) => (map.has(current) ? new Map(map).set(current, mergeListing(map.get(current) ?? [], listed)) : map));
      })
      // The list already shows the change; the next scan finds the rest.
      .catch(() => {});
  };

  const listed = listings.has(current);
  const entries = useMemo(() => listings.get(current) ?? [], [listings, current]);
  const busy = scanning || analyzing;
  const currentTotal = entries.reduce((sum, entry) => sum + entry.sizeBytes, 0);
  const trail = root ? crumbs(root, current) : [];
  const parent = trail.length > 1 ? trail[trail.length - 2] : undefined;

  const menu = useFileMenu({
    onScanFolder: (path) => void scan(path),
    onChanged: applyChange,
  });

  const activate = (entry: ScanEntry) => {
    if (entry.isDir) void drill(entry.path);
    else openPath(entry.path);
  };

  const treemapItems: TreemapItem[] = useMemo(
    () =>
      entries.slice(0, 120).map((entry, index) => ({
        key: entry.path,
        label: entry.name,
        value: entry.sizeBytes,
        drillable: entry.isDir,
        color: entry.isDir
          ? `color-mix(in srgb, var(--accent) ${Math.max(38, 92 - index * 6)}%, var(--cat-system))`
          : CATEGORY_COLOR[categoryOf(entry.name)],
      })),
    [entries],
  );

  const targets = [
    ...(disks ?? []).map((disk) => ({ value: disk.mount, label: disk.mount.replace(/\\$/, '') })),
    ...folders.slice(0, 4).map((folder) => ({ value: folder.path, label: folder.label })),
  ];

  const scanButton = (
    <Button size="sm" variant="primary" icon={FolderSearch} onClick={() => void scan(root)}>
      Scan
    </Button>
  );

  return (
    <div className="flex flex-col gap-4">
      {menu.element}
      <GlassCard className="gap-3">
        <div className="flex flex-wrap items-center gap-3">
          {targets.length > 0 ? (
            <SegmentedControl label="What to analyze" value={root} onChange={(path) => void scan(path)} options={targets} size="sm" />
          ) : (
            <Skeleton className="h-8 w-60" />
          )}
          <div className="ml-auto flex items-center gap-2">
            <SegmentedControl
              label="View"
              size="sm"
              value={view}
              onChange={setView}
              options={[
                { value: 'list', label: 'List', icon: LayoutList },
                { value: 'map', label: 'Treemap', icon: MapIcon },
              ]}
            />
            {busy ? (
              <Button size="sm" variant="ghost" icon={Square} onClick={stopFileScan}>
                Stop
              </Button>
            ) : (
              <Button size="sm" variant="secondary" icon={RefreshCw} onClick={() => void scan(root)} disabled={!root}>
                {result ? 'Scan again' : 'Scan'}
              </Button>
            )}
          </div>
        </div>
        <div className="flex min-w-0 items-center gap-1">
          <IconButton icon={ArrowUp} label="Up one level" className="h-7 w-7" disabled={!parent} onClick={() => parent && void drill(parent.path)} />
          <nav aria-label="Folder path" className="flex min-w-0 flex-wrap items-center gap-0.5 text-[12.5px]">
            {trail.map((crumb, index) => (
              <span key={crumb.path} className="flex items-center gap-0.5">
                {index > 0 && <ChevronRight size={13} className="text-faint" aria-hidden />}
                <button
                  type="button"
                  onClick={() => void drill(crumb.path)}
                  aria-current={index === trail.length - 1 ? 'location' : undefined}
                  className={cn('rounded-md px-1.5 py-0.5 transition-colors hover:bg-[var(--hover)]', index === trail.length - 1 ? 'font-semibold text-text' : 'text-muted')}
                >
                  {crumb.label}
                </button>
              </span>
            ))}
          </nav>
        </div>
        {busy && (
          <div className="flex flex-col gap-1.5" aria-live="polite">
            <ProgressBar value={null} tone="accent" label="Scanning" />
            <p className="tabular text-[11.5px] text-muted">
              {scanning ? 'Measuring folders' : 'Sorting by file type'} · {(progress?.files ?? 0).toLocaleString(locale())} files ·{' '}
              {formatBytes(progress?.bytes ?? 0)}
            </p>
          </div>
        )}
        {root && !busy && !result && !error && (
          <p className="callout text-[12.5px] text-muted" role="status">
            The scan was stopped, so folder sizes are missing. Press Scan to measure them.
          </p>
        )}
        {error && (
          <p className="callout callout-bad text-[12.5px]" role="alert">
            {error}
          </p>
        )}
      </GlassCard>

      <BentoGrid>
        <GlassCard span={8} rows={6} padded={false} className="overflow-hidden" aria-label="Folder contents">
          <div className="flex items-center justify-between border-b border-border px-5 py-3">
            <p className="text-[13px] font-semibold text-text">
              {trail[trail.length - 1]?.label ?? 'Choose a drive'}{' '}
              <span className="font-normal text-muted">· {formatBytes(currentTotal)} in {entries.length.toLocaleString(locale())} items</span>
            </p>
            <p className="text-[11px] text-faint">Right-click for actions · double-click to open</p>
          </div>
          {entries.length === 0 ? (
            root && !listed && (scanning || opening === current) ? (
              <div className="flex flex-col gap-2 p-5">
                {Array.from({ length: 8 }, (_, i) => (
                  <Skeleton key={i} className="h-8 w-full" />
                ))}
              </div>
            ) : (
              <EmptyState
                icon={FolderSearch}
                title={!root ? 'Pick a drive or folder' : listed ? 'This folder is empty' : 'Not scanned yet'}
                description="Sizes include everything inside each folder."
                action={root && !listed && !busy ? scanButton : undefined}
              />
            )
          ) : view === 'map' ? (
            <div className="h-[520px] p-3">
              <Treemap
                items={treemapItems}
                label={`Treemap of ${current}`}
                onActivate={(item) => {
                  const entry = entries.find((candidate) => candidate.path === item.key);
                  if (entry) activate(entry);
                }}
                onContextMenu={(item, at) => {
                  const entry = entries.find((candidate) => candidate.path === item.key);
                  if (entry) menu.open({ path: entry.path, name: entry.name, isDir: entry.isDir, sizeBytes: entry.sizeBytes }, at);
                }}
                onItemKeyDown={(item, event) => {
                  const entry = entries.find((candidate) => candidate.path === item.key);
                  if (entry) menu.onRowKeyDown({ path: entry.path, name: entry.name, isDir: entry.isDir, sizeBytes: entry.sizeBytes }, event);
                }}
              />
            </div>
          ) : (
            <VirtualList
              className="h-[520px] px-2 py-1"
              label={`Contents of ${current}`}
              items={entries}
              rowHeight={44}
              getKey={(entry) => entry.path}
              renderRow={(entry) => {
                const share = currentTotal > 0 ? (entry.sizeBytes / currentTotal) * 100 : 0;
                const target = { path: entry.path, name: entry.name, isDir: entry.isDir, sizeBytes: entry.sizeBytes };
                return (
                  <div
                    tabIndex={0}
                    role="button"
                    aria-label={`${entry.name}, ${formatBytes(entry.sizeBytes)}${entry.isDir ? ', folder' : ''}`}
                    aria-pressed={selected === entry.path}
                    onClick={() => setSelected(entry.path)}
                    onDoubleClick={() => activate(entry)}
                    onContextMenu={(event) => {
                      event.preventDefault();
                      setSelected(entry.path);
                      menu.open(target, { x: event.clientX, y: event.clientY });
                    }}
                    onKeyDown={(event) => {
                      if (event.key === 'Enter' && !event.altKey) activate(entry);
                      else menu.onRowKeyDown(target, event);
                    }}
                    className={cn(
                      'grid h-[42px] cursor-default grid-cols-[minmax(0,1fr)_140px_90px_96px] items-center gap-3 rounded-[10px] px-3 text-[12.5px] outline-none transition-colors hover:bg-[var(--hover)] focus-visible:ring-2 focus-visible:ring-accent',
                      selected === entry.path && 'bg-[rgb(var(--accent-rgb)/0.1)]',
                    )}
                  >
                    <span className="flex min-w-0 items-center gap-2.5">
                      {entry.isDir ? (
                        <Folder size={16} className="shrink-0 text-accent" aria-hidden />
                      ) : (
                        <FileIcon size={16} className="shrink-0" style={{ color: CATEGORY_COLOR[categoryOf(entry.name)] }} aria-hidden />
                      )}
                      <span className="truncate font-medium text-text">{entry.name}</span>
                    </span>
                    <span className="flex items-center gap-2">
                      <span className="h-1.5 flex-1 overflow-hidden rounded-full" style={{ background: 'var(--track)' }}>
                        <span className="block h-full rounded-full bg-accent" style={{ width: `${Math.max(share, 0.5)}%` }} />
                      </span>
                      <span className="tabular w-9 text-right text-[11px] text-faint">{share >= 1 ? `${Math.round(share)}%` : '<1%'}</span>
                    </span>
                    <span className="tabular text-right font-semibold text-text">{formatBytes(entry.sizeBytes)}</span>
                    <span className="truncate text-right text-[11.5px] text-muted">
                      {entry.isDir ? `${entry.files.toLocaleString(locale())} files` : entry.modifiedMs ? formatRelative(entry.modifiedMs) : ''}
                    </span>
                  </div>
                );
              }}
            />
          )}
        </GlassCard>

        <GlassCard span={4} rows={3} eyebrow="Breakdown" title={result ? formatBytes(result.totalSize) : 'Size'} subtitle={result ? `${result.totalFiles.toLocaleString(locale())} files · ${result.totalFolders.toLocaleString(locale())} folders · ${(result.elapsedMs / 1000).toFixed(1)} s` : scanning ? 'Scanning…' : 'Not scanned yet'}>
          {analysis ? (
            <>
              <div className="flex h-3 w-full overflow-hidden rounded-full" role="img" aria-label="File types by size">
                {analysis.categories.map((category) => (
                  <span key={category.category} style={{ width: `${(category.bytes / Math.max(1, analysis.totalBytes)) * 100}%`, background: CATEGORY_COLOR[category.category] }} />
                ))}
              </div>
              <ul className="mt-3 flex flex-col gap-1.5">
                {analysis.categories.slice(0, 7).map((category) => (
                  <li key={category.category} className="flex items-center gap-2 text-[12.5px]">
                    <span className="h-2.5 w-2.5 rounded-[3px]" style={{ background: CATEGORY_COLOR[category.category] }} aria-hidden />
                    <span className="flex-1 text-text">{CATEGORY_LABEL[category.category]}</span>
                    <span className="tabular text-faint">{category.files.toLocaleString(locale())}</span>
                    <span className="tabular w-16 text-right font-semibold text-text">{formatBytes(category.bytes)}</span>
                  </li>
                ))}
              </ul>
              {isDriveRoot(root) && <p className="mt-auto pt-2 text-[11px] text-faint">Windows, Program Files and ProgramData are left out of the breakdown.</p>}
            </>
          ) : busy ? (
            <div className="flex flex-col gap-2">
              <Skeleton className="h-3 w-full" />
              <Skeleton className="h-24 w-full" />
            </div>
          ) : (
            <EmptyState icon={FolderSearch} title="No breakdown yet" description="A full scan sorts the files by type." action={root ? scanButton : undefined} />
          )}
        </GlassCard>

        <GlassCard span={4} rows={3} eyebrow="Largest files" title={analysis ? `Top ${Math.min(8, analysis.largest.length)}` : busy ? 'Finding big files…' : 'Not searched yet'}>
          {!analysis && !busy && <p className="text-[12.5px] text-muted">A full scan also lists the biggest files.</p>}
          <ul className="-mx-2 flex flex-col">
            {analysis?.largest.slice(0, 8).map((file) => {
              const target = { path: file.path, name: file.name, isDir: false, sizeBytes: file.sizeBytes };
              return (
                <li key={file.path}>
                  <button
                    type="button"
                    title={file.path}
                    onDoubleClick={() => openPath(file.path)}
                    onContextMenu={(event) => {
                      event.preventDefault();
                      menu.open(target, { x: event.clientX, y: event.clientY });
                    }}
                    onKeyDown={(event) => menu.onRowKeyDown(target, event)}
                    className="flex w-full items-center gap-2 rounded-[10px] px-2 py-1.5 text-left text-[12.5px] transition-colors hover:bg-[var(--hover)]"
                  >
                    <FileIcon size={14} className="shrink-0" style={{ color: CATEGORY_COLOR[file.category] }} aria-hidden />
                    <span className="min-w-0 flex-1 truncate text-text">{file.name}</span>
                    <span className="tabular font-semibold text-text">{formatBytes(file.sizeBytes)}</span>
                  </button>
                </li>
              );
            })}
            {!analysis && busy && <Skeleton className="mx-2 h-40" />}
          </ul>
        </GlassCard>
      </BentoGrid>
    </div>
  );
}
