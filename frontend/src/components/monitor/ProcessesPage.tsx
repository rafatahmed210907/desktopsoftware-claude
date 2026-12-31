import { locale, within, decimal } from '../../lang/say';
import { ArrowDown, ArrowUp, Boxes, ClipboardCopy, Cpu, FolderOpen, Gauge, Globe, HardDrive, Layers, MemoryStick, Search, ShieldCheck, XCircle } from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { cn } from '../../lib/cn';
import { formatBytes, formatRate } from '../../lib/format';
import { openLink } from '../../lib/links';
import { useMetricsStore } from '../../stores/metricsStore';
import { notify } from '../../stores/notificationStore';
import type { Priority, ProcessInfo } from '../../types/monitor';
import { BentoGrid } from '../ui/Bento';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { ContextMenu } from '../ui/ContextMenu';
import { Badge, EmptyState, Skeleton } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import type { MenuEntry, MenuPosition } from '../ui/menu';
import { SegmentedControl } from '../ui/SegmentedControl';
import { VirtualList } from '../ui/VirtualList';

const PRIORITY_NAME: Record<Priority, string> = { high: 'High', aboveNormal: 'Above normal', normal: 'Normal', belowNormal: 'Below normal', idle: 'Low' };

const POLL_MS = 2000;
type SortKey = 'name' | 'cpu' | 'memory' | 'disk' | 'pid';

/** One table row: a single process, or every process sharing a name. */
interface Row {
  key: string;
  name: string;
  pids: number[];
  exe: string | null;
  cpu: number;
  memory: number;
  disk: number;
  critical: boolean;
}

function toRows(list: ProcessInfo[], grouped: boolean): Row[] {
  if (!grouped) {
    return list.map((p) => ({
      key: String(p.pid),
      name: p.name,
      pids: [p.pid],
      exe: p.exe,
      cpu: p.cpuPercent,
      memory: p.memoryBytes,
      disk: p.diskReadPerSec + p.diskWritePerSec,
      critical: p.critical,
    }));
  }
  const groups = new Map<string, Row>();
  for (const p of list) {
    const key = p.name.toLowerCase();
    const row = groups.get(key);
    if (row) {
      row.pids.push(p.pid);
      row.cpu += p.cpuPercent;
      row.memory += p.memoryBytes;
      row.disk += p.diskReadPerSec + p.diskWritePerSec;
      row.critical ||= p.critical;
    } else {
      groups.set(key, { key, name: p.name, pids: [p.pid], exe: p.exe, cpu: p.cpuPercent, memory: p.memoryBytes, disk: p.diskReadPerSec + p.diskWritePerSec, critical: p.critical });
    }
  }
  return [...groups.values()];
}

/** Ending one process of an app often ends its children; those are gone, not failed. */
const alreadyGone = (error: unknown) => /already exited/i.test(messageOf(error));

/** Heat tint for a busy cell, like Task Manager's yellow columns. */
function heat(fraction: number): string | undefined {
  if (fraction < 0.05) return undefined;
  return `rgb(var(--warn-rgb) / ${Math.min(0.35, fraction * 0.6).toFixed(2)})`;
}

/**
 * Task-manager style process list: live CPU, memory and disk per app,
 * grouped by app or per process, with End task (confirmed, never for
 * Windows-critical processes) and priority from the right-click menu.
 */
export function ProcessesPage() {
  const [list, setList] = useState<ProcessInfo[] | null>(null);
  const [query, setQuery] = useState('');
  const [grouped, setGrouped] = useState(true);
  const [sort, setSort] = useState<{ key: SortKey; desc: boolean }>({ key: 'memory', desc: true });
  const [menu, setMenu] = useState<{ row: Row; at: MenuPosition } | null>(null);
  const [ending, setEnding] = useState<Row | null>(null);
  const [busy, setBusy] = useState(false);
  const latest = useMetricsStore((s) => s.latest);

  const refresh = useCallback(() => {
    invoke<ProcessInfo[]>('process_list')
      .then(setList)
      .catch(() => setList((current) => current ?? []));
  }, []);

  useEffect(() => {
    refresh();
    const timer = window.setInterval(() => {
      if (!document.hidden) refresh();
    }, POLL_MS);
    return () => window.clearInterval(timer);
  }, [refresh]);

  const rows = useMemo(() => {
    const needle = query.toLowerCase();
    const filtered = (list ?? []).filter((p) => p.name.toLowerCase().includes(needle) || String(p.pid) === needle);
    const value = (row: Row): number | string =>
      sort.key === 'name' ? row.name.toLowerCase() : sort.key === 'cpu' ? row.cpu : sort.key === 'memory' ? row.memory : sort.key === 'disk' ? row.disk : (row.pids[0] ?? 0);
    return toRows(filtered, grouped).sort((a, b) => {
      const [x, y] = [value(a), value(b)];
      const order = x < y ? -1 : x > y ? 1 : 0;
      return sort.desc ? -order : order;
    });
  }, [list, query, grouped, sort]);

  const totals = useMemo(
    () => (list ?? []).reduce((sum, p) => ({ cpu: sum.cpu + p.cpuPercent, memory: sum.memory + p.memoryBytes, disk: sum.disk + p.diskReadPerSec + p.diskWritePerSec }), { cpu: 0, memory: 0, disk: 0 }),
    [list],
  );
  const totalMemory = (latest?.memory.totalMb ?? 0) * 1024 * 1024;

  const endTask = async () => {
    if (!ending) return;
    setBusy(true);
    const results = await Promise.allSettled(ending.pids.map((pid) => invoke<string>('process_kill', { pid })));
    let failed = ending.pids.flatMap((pid, index) => {
      const result = results[index];
      return result?.status === 'rejected' && !alreadyGone(result.reason) ? [{ pid, reason: result.reason as unknown }] : [];
    });
    if (failed.length > 0) {
      // Windows also refuses to end a process that is just going away: only one that still runs has failed.
      const now = await invoke<ProcessInfo[]>('process_list').catch(() => null);
      if (now) failed = failed.filter(({ pid }) => now.some((process) => process.pid === pid));
    }
    if (failed.length === 0) notify('medium', 'Task ended', `${ending.name}${ending.pids.length > 1 ? ` (${ending.pids.length} processes)` : ''}`);
    else notify('high', `Couldn't end ${ending.name}`, `${ending.pids.length > 1 ? `${failed.length} of ${ending.pids.length} processes still run: ` : ''}${messageOf(failed[0]?.reason)}`);
    setBusy(false);
    setEnding(null);
    refresh();
  };

  const setPriority = (row: Row, priority: Priority) => {
    void Promise.allSettled(row.pids.map((pid) => invoke('process_set_priority', { pid, priority }))).then((results) => {
      const failed = results.find((result) => result.status === 'rejected');
      if (failed) notify('high', 'Priority not changed', messageOf((failed as PromiseRejectedResult).reason));
      else notify('low', 'Priority changed', `${row.name} now runs at ${within(PRIORITY_NAME[priority])} priority.`);
    });
  };

  const entries: MenuEntry[] = menu
    ? [
        {
          id: 'end',
          label: menu.row.pids.length > 1 ? `End task (${menu.row.pids.length} processes)` : 'End task',
          icon: XCircle,
          danger: true,
          shortcut: 'Del',
          disabled: menu.row.critical,
          onSelect: () => setEnding(menu.row),
        },
        {
          id: 'priority',
          label: 'Set priority',
          icon: Gauge,
          disabled: menu.row.critical,
          submenu: (
            [
              ['high', 'High'],
              ['aboveNormal', 'Above normal'],
              ['normal', 'Normal'],
              ['belowNormal', 'Below normal'],
              ['idle', 'Low'],
            ] as [Priority, string][]
          ).map(([id, label]) => ({ id, label, onSelect: () => setPriority(menu.row, id) })),
        },
        { kind: 'separator', id: 's1' },
        { id: 'location', label: 'Open file location', icon: FolderOpen, disabled: !menu.row.exe, onSelect: () => menu.row.exe && void invoke('reveal_path', { path: menu.row.exe }).catch((err) => notify('high', 'Could not open File Explorer', messageOf(err))) },
        {
          id: 'copy',
          label: 'Copy path',
          icon: ClipboardCopy,
          disabled: !menu.row.exe,
          onSelect: () =>
            menu.row.exe &&
            void navigator.clipboard.writeText(menu.row.exe).then(
              () => notify('low', 'Path copied', menu.row.exe ?? ''),
              () => notify('high', 'Could not copy', 'The clipboard is not available right now.'),
            ),
        },
        {
          id: 'search',
          label: 'Search online',
          icon: Globe,
          onSelect: () => openLink(`https://duckduckgo.com/?q=${encodeURIComponent(`${menu.row.name} process`)}`),
        },
      ]
    : [];

  const header = (key: SortKey, label: string, align: 'left' | 'right' = 'right') => (
    <button
      type="button"
      onClick={() => setSort((current) => ({ key, desc: current.key === key ? !current.desc : key !== 'name' }))}
      className={cn('flex items-center gap-1 text-[11px] font-semibold uppercase tracking-wider transition-colors', sort.key === key ? 'text-accent' : 'text-faint hover:text-muted', align === 'right' ? 'justify-end' : 'justify-start')}
      aria-sort={sort.key === key ? (sort.desc ? 'descending' : 'ascending') : 'none'}
    >
      {label}
      {sort.key === key && (sort.desc ? <ArrowDown size={11} aria-hidden /> : <ArrowUp size={11} aria-hidden />)}
    </button>
  );

  return (
    <div className="flex flex-col gap-4">
      <BentoGrid>
        <GlassCard span={3} eyebrow="Processes" title={list ? list.length.toLocaleString(locale()) : '–'} actions={<Boxes size={16} className="text-accent" aria-hidden />} />
        <GlassCard span={3} eyebrow="CPU" title={`${Math.round(latest?.cpu.usagePercent ?? totals.cpu)}%`} actions={<Cpu size={16} className="text-accent" aria-hidden />} />
        <GlassCard span={3} eyebrow="Memory" title={latest ? `${Math.round(latest.memory.usagePercent)}%` : formatBytes(totals.memory)} actions={<MemoryStick size={16} className="text-accent" aria-hidden />} />
        <GlassCard span={3} eyebrow="Disk" title={`${formatRate(totals.disk)}`} actions={<HardDrive size={16} className="text-accent" aria-hidden />} />
      </BentoGrid>

      <GlassCard padded={false} className="overflow-hidden">
        <div className="flex flex-wrap items-center gap-3 border-b border-border px-4 py-3">
          <label className="relative min-w-[220px] flex-1">
            <Search size={14} className="absolute left-3 top-1/2 -translate-y-1/2 text-faint" aria-hidden />
            <input className="field w-full pl-9" placeholder="Search by name or PID" value={query} onChange={(event) => setQuery(event.target.value)} aria-label="Search processes" />
          </label>
          <SegmentedControl
            label="Grouping"
            size="sm"
            value={grouped ? 'apps' : 'all'}
            onChange={(value) => setGrouped(value === 'apps')}
            options={[
              { value: 'apps', label: 'By app', icon: Layers },
              { value: 'all', label: 'Every process', icon: Boxes },
            ]}
          />
          <span className="text-[11px] text-faint">Right-click a row for actions · updates every 2 s</span>
        </div>
        <div className="grid grid-cols-[minmax(0,1fr)_80px_110px_110px_80px] gap-3 px-6 pb-1 pt-2.5">
          {header('name', 'Name', 'left')}
          {header('cpu', 'CPU')}
          {header('memory', 'Memory')}
          {header('disk', 'Disk')}
          {header('pid', grouped ? 'Count' : 'PID')}
        </div>
        {list === null ? (
          <div className="flex flex-col gap-2 p-4">
            {Array.from({ length: 10 }, (_, i) => (
              <Skeleton key={i} className="h-8 w-full" />
            ))}
          </div>
        ) : rows.length === 0 ? (
          <EmptyState icon={Search} title="No processes match" description="Try another name or PID." />
        ) : (
          <VirtualList
            className="h-[560px] px-3 pb-2"
            label="Processes"
            items={rows}
            rowHeight={38}
            getKey={(row) => row.key}
            renderRow={(row) => (
              <div
                tabIndex={0}
                role="button"
                aria-label={`${row.name}, CPU ${decimal(row.cpu, 1)}%, memory ${formatBytes(row.memory)}`}
                onContextMenu={(event) => {
                  event.preventDefault();
                  setMenu({ row, at: { x: event.clientX, y: event.clientY } });
                }}
                onKeyDown={(event) => {
                  if (event.key === 'Delete' && !row.critical) setEnding(row);
                  if (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')) {
                    event.preventDefault();
                    const rect = event.currentTarget.getBoundingClientRect();
                    setMenu({ row, at: { x: rect.left + 24, y: rect.bottom - 4 } });
                  }
                }}
                className="grid h-[36px] grid-cols-[minmax(0,1fr)_80px_110px_110px_80px] items-center gap-3 rounded-[10px] px-3 text-[12.5px] outline-none transition-colors hover:bg-[var(--hover)] focus-visible:ring-2 focus-visible:ring-accent"
              >
                <span className="flex min-w-0 items-center gap-2">
                  <span className="truncate font-medium text-text">{row.name}</span>
                  {row.critical && <ShieldCheck size={12} className="shrink-0 text-faint" aria-label="Windows process" />}
                  {grouped && row.pids.length > 1 && <Badge tone="neutral">{row.pids.length}</Badge>}
                </span>
                <span className="tabular rounded-md px-1.5 py-0.5 text-right text-text" style={{ background: heat(row.cpu / 100) }}>
                  {decimal(row.cpu, 1)}%
                </span>
                <span className="tabular rounded-md px-1.5 py-0.5 text-right text-text" style={{ background: totalMemory ? heat(row.memory / totalMemory) : undefined }}>
                  {formatBytes(row.memory)}
                </span>
                <span className="tabular text-right text-muted">{row.disk > 0 ? formatRate(row.disk) : '0 B/s'}</span>
                <span className="tabular text-right text-faint">{grouped ? row.pids.length : row.pids[0]}</span>
              </div>
            )}
          />
        )}
      </GlassCard>

      <ContextMenu position={menu?.at ?? null} entries={entries} onClose={() => setMenu(null)} label={menu ? `Actions for ${menu.row.name}` : 'Process actions'} />
      <ConfirmDialog
        open={ending !== null}
        tone="danger"
        busy={busy}
        title={`End ${ending?.name}?`}
        body={`${ending?.pids.length === 1 ? 'The process' : `All ${ending?.pids.length} processes`} will be closed immediately. Unsaved work in it will be lost.`}
        confirmLabel="End task"
        onCancel={() => setEnding(null)}
        onConfirm={() => void endTask()}
      />
    </div>
  );
}
