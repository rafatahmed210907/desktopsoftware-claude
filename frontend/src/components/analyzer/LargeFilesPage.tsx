import { locale } from '../../lang/say';
import { CheckSquare, Copy, File as FileIcon, FolderSearch, Search, Square, Trash2 } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf, wasCancelled } from '../../lib/errors';
import { onBackendEvent } from '../../lib/events';
import { applyToDuplicates, applyToFiles, copiesOf, listedMarks, movedPath, withoutFiles } from '../../lib/fileChange';
import type { FileChange } from '../../lib/fileChange';
import { runFileScan, stopFileScan } from '../../lib/fileScan';
import { cn } from '../../lib/cn';
import { formatBytes } from '../../lib/format';
import { openPath } from '../../lib/links';
import { formatRelative } from '../../lib/time';
import { CATEGORY_COLOR, CATEGORY_LABEL, DUPLICATES_PROGRESS_EVENT } from '../../types/files';
import { notify } from '../../stores/notificationStore';
import type { Analysis, DuplicateFile, DuplicateGroup, DuplicateProgress, DuplicateReport, FileCategory, KnownFolder } from '../../types/files';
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

/** One line of the duplicates list: the head of a group, or one of its copies. */
type Line = { group: DuplicateGroup; file?: DuplicateFile; index: number; last: boolean };

const HEAD_HEIGHT = 40;
const FILE_HEIGHT = 44;
/** Space below a group. */
const GROUP_GAP = 12;

const heightOf = (line: Line) => (!line.file ? HEAD_HEIGHT : line.last ? FILE_HEIGHT + GROUP_GAP : FILE_HEIGHT);

function linesOf(report: DuplicateReport): Line[] {
  return report.groups.flatMap((group) => [
    { group, index: -1, last: false },
    ...group.files.map((file, index) => ({ group, file, index, last: index === group.files.length - 1 })),
  ]);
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
  /** The user stopped the search. */
  const [stopped, setStopped] = useState(false);
  /** Results of an older search are ignored. */
  const searchId = useRef(0);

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

  // Leaving the page stops the search: nobody waits for it any more.
  useEffect(
    () => () => {
      searchId.current += 1;
      stopFileScan();
    },
    [],
  );

  const run = async () => {
    if (!root) return;
    const id = ++searchId.current;
    setBusy(true);
    setStopped(false);
    setError(null);
    setProgress(null);
    try {
      if (mode === 'large') {
        const found = await runFileScan<Analysis>('analyze_folder', { path: root, skipSystem: /^[a-z]:\\?$/i.test(root) });
        if (id === searchId.current) setAnalysis(found);
      } else {
        const found = await runFileScan<DuplicateReport>('find_duplicates', { path: root, minSize: minMb * MB });
        if (id !== searchId.current) return;
        setReport(found);
        setMarked(copiesOf(found));
      }
    } catch (err) {
      if (id !== searchId.current) return;
      if (wasCancelled(err)) setStopped(true);
      else setError(messageOf(err));
    } finally {
      if (id === searchId.current) setBusy(false);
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
      const left = new Set(failed);
      const next = report && withoutFiles(report, new Set(paths.filter((path) => !left.has(path))));
      setReport(next);
      // What could not be moved stays ticked, for another try.
      setMarked(next ? listedMarks(next, left) : new Set());
    } catch (err) {
      notify('high', 'Could not move the files to the Recycle Bin', messageOf(err));
    } finally {
      setRemoving(false);
      setConfirming(false);
    }
  };

  /** A rename or removal from the menu: the search result and the ticks stay. */
  const applyChange = (change: FileChange) => {
    setAnalysis((known) => known && { ...known, largest: applyToFiles(known.largest, change) });
    if (!report) return;
    const next = applyToDuplicates(report, change);
    setReport(next);
    setMarked(listedMarks(next, new Set([...marked].flatMap((path) => movedPath(path, change) ?? []))));
  };

  const menu = useFileMenu({ onChanged: applyChange });
  const lines = useMemo(() => (report ? linesOf(report) : []), [report]);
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
              <Button size="sm" variant="ghost" icon={Square} onClick={stopFileScan}>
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
                  ? `Comparing contents · ${progress.done.toLocaleString(locale())} of ${progress.total.toLocaleString(locale())} candidates`
                  : `Listing files · ${(progress?.files ?? 0).toLocaleString(locale())} found`}
            </p>
          </div>
        )}
        {stopped && !busy && (
          <p className="text-[12px] text-muted" role="status">
            The search was stopped.
          </p>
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
              ? `${groupsTotal} group${groupsTotal === 1 ? '' : 's'} · ${report.filesScanned.toLocaleString(locale())} files checked in ${(report.elapsedMs / 1000).toFixed(1)} s · identical content, not just names`
              : 'Byte-for-byte identical files, compared by size and then content hash.'
          }
          actions={
            report &&
            groupsTotal > 0 && (
              <>
                <Button size="sm" variant="ghost" icon={CheckSquare} onClick={() => setMarked(copiesOf(report))}>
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
            <VirtualList
              className="h-[560px]"
              label="Duplicate files"
              items={lines}
              rowHeight={heightOf}
              getKey={({ group, file }) => file?.path ?? group.hash}
              renderRow={({ group, file, index, last }) => {
                if (!file) {
                  return (
                    <div className="flex h-full items-center justify-between gap-3 rounded-t-[var(--r-md)] px-5 text-[12px]" style={{ background: 'var(--surface-sunken)' }}>
                      <span className="font-semibold text-text">
                        {group.files.length} copies · {formatBytes(group.sizeBytes)} each
                      </span>
                      <span className="text-muted">{formatBytes(group.wastedBytes)} wasted</span>
                    </div>
                  );
                }
                const target = { path: file.path, name: nameOf(file.path), isDir: false, sizeBytes: group.sizeBytes };
                return (
                  <div className={cn('px-3', last && 'rounded-b-[var(--r-md)]')} style={{ height: FILE_HEIGHT, background: 'var(--surface-sunken)' }}>
                    <label
                      className="flex h-[42px] cursor-pointer items-center gap-2.5 rounded-[8px] px-2 text-[12.5px] transition-colors hover:bg-[var(--hover)]"
                      onContextMenu={(event) => {
                        event.preventDefault();
                        menu.open(target, { x: event.clientX, y: event.clientY });
                      }}
                      onKeyDown={(event) => menu.onRowKeyDown(target, event)}
                    >
                      <input type="checkbox" checked={marked.has(file.path)} onChange={() => toggle(file.path)} aria-label={`Recycle ${file.path}`} />
                      <span className="min-w-0 flex-1">
                        <span className="block truncate font-medium text-text">{nameOf(file.path)}</span>
                        <span className="selectable block truncate text-[11px] text-faint">{folderOf(file.path)}</span>
                      </span>
                      {index === 0 && <span className="rounded-full px-2 py-0.5 text-[10.5px] font-semibold text-good" style={{ background: 'rgb(var(--good-rgb) / 0.12)' }}>Oldest</span>}
                      {file.modifiedMs && <span className="text-[11px] text-muted">{formatRelative(file.modifiedMs)}</span>}
                    </label>
                  </div>
                );
              }}
            />
          )}
        </GlassCard>
      ) : (
        <GlassCard
          title={analysis ? `${analysis.largest.length} largest files` : 'Largest files'}
          subtitle={analysis ? `${formatBytes(analysis.totalBytes)} across ${analysis.totalFiles.toLocaleString(locale())} files` : 'The 100 biggest files in the folder, any type.'}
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
                    onDoubleClick={() => openPath(file.path)}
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
