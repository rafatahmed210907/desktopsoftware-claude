import { CheckSquare, Copy, File as FileIcon, FolderSearch, Search, Square, Trash2 } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { useEffect, useMemo, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { onBackendEvent } from '../../lib/events';
import { formatBytes } from '../../lib/format';
import { springSoft } from '../../lib/motion';
import { formatRelative } from '../../lib/time';
import { CATEGORY_COLOR, CATEGORY_LABEL, DUPLICATES_PROGRESS_EVENT } from '../../types/files';
import type { Analysis, DuplicateProgress, DuplicateReport, FileCategory, KnownFolder } from '../../types/files';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { EmptyState, ProgressBar } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { SegmentedControl } from '../ui/SegmentedControl';
import { VirtualList } from '../ui/VirtualList';
import { useFileMenu } from './useFileMenu';

type Mode = 'large' | 'duplicates';
const MB = 1024 * 1024;

function nameOf(path: string): string {
  return path.split('\\').pop() ?? path;
}

function folderOf(path: string): string {
  const index = path.lastIndexOf('\\');
  return index > 0 ? path.slice(0, index) : path;
}

/** Largest files and byte-identical duplicates, with safe bulk removal. */
export function LargeFilesPage() {
  const [mode, setMode] = useState<Mode>('duplicates');
  const [folders, setFolders] = useState<KnownFolder[]>([]);
  const [root, setRoot] = useState('');
  const [minMb, setMinMb] = useState(1);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [analysis, setAnalysis] = useState<Analysis | null>(null);
  const [category, setCategory] = useState<FileCategory | 'all'>('all');
  const [report, setReport] = useState<DuplicateReport | null>(null);
  const [progress, setProgress] = useState<DuplicateProgress | null>(null);
  const [marked, setMarked] = useState<Set<string>>(new Set());
  const [confirming, setConfirming] = useState(false);
  const [removing, setRemoving] = useState(false);

  useEffect(() => {
    invoke<KnownFolder[]>('known_folders')
      .then((list) => {
        setFolders(list);
        setRoot((current) => current || list[0]?.path || '');
      })
      .catch(() => setFolders([]));
  }, []);

  useEffect(() => {
    let stop: (() => void) | undefined;
    let cancelled = false;
    void onBackendEvent<DuplicateProgress>(DUPLICATES_PROGRESS_EVENT, setProgress).then((fn) => {
      if (cancelled) fn();
      else stop = fn;
    });
    return () => {
      cancelled = true;
      stop?.();
    };
  }, []);

  const run = async () => {
    if (!root) return;
    setBusy(true);
    setError(null);
    setProgress(null);
    try {
      if (mode === 'large') {
        setAnalysis(await invoke<Analysis>('analyze_folder', { path: root, skipSystem: /^[a-z]:\\?$/i.test(root) }));
      } else {
        const found = await invoke<DuplicateReport>('find_duplicates', { path: root, minSize: minMb * MB });
        setReport(found);
        // Pre-select every copy except the oldest (the likely original).
        setMarked(new Set(found.groups.flatMap((group) => group.files.slice(1).map((file) => file.path))));
      }
    } catch (err) {
      setError(String(err).replace(/^.*?: /, ''));
    } finally {
      setBusy(false);
    }
  };

  const markedBytes = useMemo(() => {
    if (!report) return 0;
    return report.groups.reduce((sum, group) => sum + group.files.filter((file) => marked.has(file.path)).length * group.sizeBytes, 0);
  }, [report, marked]);

  // Groups where every copy is selected would lose the file entirely.
  const wipedGroups = useMemo(
    () => report?.groups.filter((group) => group.files.every((file) => marked.has(file.path))).length ?? 0,
    [report, marked],
  );

  const toggle = (path: string) =>
    setMarked((current) => {
      const next = new Set(current);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });

  const removeMarked = async () => {
    setRemoving(true);
    const paths = [...marked];
    try {
      const failed = await invoke<string[]>('delete_many_to_bin', { paths });
      const gone = new Set(paths.filter((path) => !failed.includes(path)));
      setReport((current) =>
        current
          ? {
              ...current,
              groups: current.groups
                .map((group) => ({ ...group, files: group.files.filter((file) => !gone.has(file.path)) }))
                .filter((group) => group.files.length > 1),
            }
          : current,
      );
      setMarked(new Set(failed));
    } finally {
      setRemoving(false);
      setConfirming(false);
    }
  };

  const menu = useFileMenu({ onChanged: () => void run() });
  const largest = (analysis?.largest ?? []).filter((file) => category === 'all' || file.category === category);
  const groupsTotal = report?.groups.length ?? 0;

  return (
    <div className="flex flex-col gap-4">
      {menu.element}
      <GlassCard className="gap-3">
        <div className="flex flex-wrap items-center gap-3">
          <SegmentedControl
            label="Mode"
            value={mode}
            onChange={setMode}
            options={[
              { value: 'duplicates', label: 'Duplicates', icon: Copy },
              { value: 'large', label: 'Largest files', icon: FileIcon },
            ]}
          />
          <SegmentedControl label="Where to look" size="sm" value={root} onChange={setRoot} options={folders.slice(0, 6).map((folder) => ({ value: folder.path, label: folder.label }))} />
          {mode === 'duplicates' && (
            <SegmentedControl
              label="Minimum size"
              size="sm"
              value={minMb}
              onChange={setMinMb}
              options={[
                { value: 1, label: '≥ 1 MB' },
                { value: 10, label: '≥ 10 MB' },
                { value: 100, label: '≥ 100 MB' },
              ]}
            />
          )}
          <div className="ml-auto flex gap-2">
            {busy ? (
              <Button size="sm" variant="ghost" icon={Square} onClick={() => void invoke('scan_cancel')}>
                Stop
              </Button>
            ) : (
              <Button size="sm" variant="primary" icon={Search} onClick={() => void run()} disabled={!root}>
                {mode === 'duplicates' ? 'Find duplicates' : 'Find large files'}
              </Button>
            )}
          </div>
        </div>
        <input className="field w-full" value={root} onChange={(event) => setRoot(event.target.value)} aria-label="Folder to search" spellCheck={false} />
        {busy && (
          <div className="flex flex-col gap-1.5" aria-live="polite">
            <ProgressBar
              value={progress?.stage === 'comparing' && progress.total > 0 ? (progress.done / progress.total) * 100 : null}
              tone="accent"
              label="Search progress"
            />
            <p className="tabular text-[11.5px] text-muted">
              {mode === 'large'
                ? 'Measuring every file…'
                : progress?.stage === 'comparing'
                  ? `Comparing contents · ${progress.done.toLocaleString()} of ${progress.total.toLocaleString()} candidates`
                  : `Listing files · ${(progress?.files ?? 0).toLocaleString()} found`}
            </p>
          </div>
        )}
        {error && (
          <p className="callout callout-bad text-[12.5px]" role="alert">
            {error}
          </p>
        )}
      </GlassCard>

      {mode === 'duplicates' ? (
        <GlassCard
          title={report ? `${formatBytes(report.wastedBytes)} in duplicates` : 'Duplicate files'}
          subtitle={
            report
              ? `${groupsTotal} group${groupsTotal === 1 ? '' : 's'} · ${report.filesScanned.toLocaleString()} files checked in ${(report.elapsedMs / 1000).toFixed(1)} s · identical content, not just names`
              : 'Byte-for-byte identical files, compared by size and then content hash.'
          }
          actions={
            report &&
            groupsTotal > 0 && (
              <>
                <Button size="sm" variant="ghost" icon={CheckSquare} onClick={() => setMarked(new Set(report.groups.flatMap((g) => g.files.slice(1).map((f) => f.path))))}>
                  Keep oldest
                </Button>
                <Button size="sm" variant="ghost" onClick={() => setMarked(new Set())}>
                  Clear
                </Button>
                <Button size="sm" variant="danger" icon={Trash2} disabled={marked.size === 0} onClick={() => setConfirming(true)}>
                  Recycle {marked.size} ({formatBytes(markedBytes)})
                </Button>
              </>
            )
          }
        >
          {!report ? (
            <EmptyState icon={Copy} title="Find copies wasting space" description="Pick a folder and press Find duplicates. Windows system folders are never searched." />
          ) : groupsTotal === 0 ? (
            <EmptyState icon={Copy} title="No duplicates here" description="Every file in this folder is unique at this size." />
          ) : (
            <ul className="flex flex-col gap-2">
              <AnimatePresence initial={false}>
                {report.groups.slice(0, 200).map((group) => (
                  <motion.li key={group.hash} layout exit={{ opacity: 0, height: 0 }} transition={springSoft} className="rounded-[var(--r-md)] p-3" style={{ background: 'var(--surface-sunken)' }}>
                    <div className="mb-1.5 flex items-center justify-between text-[12px]">
                      <span className="font-semibold text-text">
                        {group.files.length} copies · {formatBytes(group.sizeBytes)} each
                      </span>
                      <span className="text-muted">{formatBytes(group.wastedBytes)} wasted</span>
                    </div>
                    <ul className="flex flex-col">
                      {group.files.map((file, index) => {
                        const target = { path: file.path, name: nameOf(file.path), isDir: false, sizeBytes: group.sizeBytes };
                        return (
                          <li key={file.path}>
                            <label
                              className="flex cursor-pointer items-center gap-2.5 rounded-[8px] px-2 py-1.5 text-[12.5px] transition-colors hover:bg-[var(--hover)]"
                              onContextMenu={(event) => {
                                event.preventDefault();
                                menu.open(target, { x: event.clientX, y: event.clientY });
                              }}
                            >
                              <input type="checkbox" checked={marked.has(file.path)} onChange={() => toggle(file.path)} aria-label={`Recycle ${file.path}`} />
                              <span className="min-w-0 flex-1">
                                <span className="block truncate font-medium text-text">{nameOf(file.path)}</span>
                                <span className="selectable block truncate text-[11px] text-faint">{folderOf(file.path)}</span>
                              </span>
                              {index === 0 && <span className="rounded-full px-2 py-0.5 text-[10.5px] font-semibold text-good" style={{ background: 'rgb(var(--good-rgb) / 0.12)' }}>Oldest</span>}
                              {file.modifiedMs && <span className="text-[11px] text-muted">{formatRelative(file.modifiedMs)}</span>}
                            </label>
                          </li>
                        );
                      })}
                    </ul>
                  </motion.li>
                ))}
              </AnimatePresence>
            </ul>
          )}
        </GlassCard>
      ) : (
        <GlassCard
          title={analysis ? `${analysis.largest.length} largest files` : 'Largest files'}
          subtitle={analysis ? `${formatBytes(analysis.totalBytes)} across ${analysis.totalFiles.toLocaleString()} files` : 'The 100 biggest files in the folder, any type.'}
          actions={
            analysis && (
              <SegmentedControl
                label="File type"
                size="sm"
                value={category}
                onChange={setCategory}
                options={[{ value: 'all' as const, label: 'All' }, ...analysis.categories.slice(0, 5).map((c) => ({ value: c.category, label: CATEGORY_LABEL[c.category] }))]}
              />
            )
          }
        >
          {!analysis ? (
            <EmptyState icon={FolderSearch} title="See what's taking space" description="Pick a folder and press Find large files." />
          ) : (
            <VirtualList
              className="h-[520px]"
              label="Largest files"
              items={largest}
              rowHeight={46}
              getKey={(file) => file.path}
              renderRow={(file) => {
                const target = { path: file.path, name: file.name, isDir: false, sizeBytes: file.sizeBytes };
                return (
                  <div
                    tabIndex={0}
                    role="button"
                    aria-label={`${file.name}, ${formatBytes(file.sizeBytes)}`}
                    onDoubleClick={() => void invoke('file_open', { path: file.path }).catch(() => {})}
                    onContextMenu={(event) => {
                      event.preventDefault();
                      menu.open(target, { x: event.clientX, y: event.clientY });
                    }}
                    onKeyDown={(event) => menu.onRowKeyDown(target, event)}
                    className="flex h-[44px] items-center gap-3 rounded-[10px] px-3 text-[12.5px] outline-none transition-colors hover:bg-[var(--hover)] focus-visible:ring-2 focus-visible:ring-accent"
                  >
                    <span className="h-7 w-1 rounded-full" style={{ background: CATEGORY_COLOR[file.category] }} aria-hidden />
                    <span className="min-w-0 flex-1">
                      <span className="block truncate font-medium text-text">{file.name}</span>
                      <span className="selectable block truncate text-[11px] text-faint">{folderOf(file.path)}</span>
                    </span>
                    <span className="text-[11px] text-muted">{CATEGORY_LABEL[file.category]}</span>
                    <span className="tabular w-20 text-right font-semibold text-text">{formatBytes(file.sizeBytes)}</span>
                  </div>
                );
              }}
            />
          )}
        </GlassCard>
      )}

      <ConfirmDialog
        open={confirming}
        tone="danger"
        busy={removing}
        title={`Move ${marked.size} file${marked.size === 1 ? '' : 's'} to the Recycle Bin?`}
        body={
          <>
            {formatBytes(markedBytes)} of duplicate copies will go to the Recycle Bin, where you can restore them.
            {wipedGroups > 0 && (
              <span className="callout callout-warn mt-3 block text-text">
                In {wipedGroups} group{wipedGroups === 1 ? '' : 's'} you selected every copy, so no copy of that file would be left outside the Recycle Bin.
              </span>
            )}
          </>
        }
        confirmLabel="Move to Recycle Bin"
        onCancel={() => setConfirming(false)}
        onConfirm={() => void removeMarked()}
      />
    </div>
  );
}
