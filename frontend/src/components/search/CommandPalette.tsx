import { Search } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { fuzzyScore } from '../../lib/fuzzy';
import { useUiStore } from '../../stores/uiStore';
import type { DiskInfo } from '../../types/metrics';
import type { DebloatItem, StartupEntry } from '../../types/maintenance';
import type { ViewId } from '../../types/models';

interface SearchResult {
  id: string;
  title: string;
  trail: string;
  keywords: string;
  view: ViewId;
  /** Pre-fills the destination page's filter when navigating. */
  pendingSearch?: string;
}

const PAGES: SearchResult[] = [
  { id: 'page-dashboard', title: 'Dashboard', trail: 'Home / Dashboard', keywords: 'home overview metrics welcome', view: 'dashboard' },
  { id: 'page-disks', title: 'Disks & explorer', trail: 'Workspace / Disks', keywords: 'storage smart health files folders tree size', view: 'disks' },
  { id: 'page-cleaner', title: 'Cleaner', trail: 'Optimize / Cleaner', keywords: 'clean temp prefetch recycle bin quarantine', view: 'cleaner' },
  { id: 'page-startup', title: 'Startup apps', trail: 'Optimize / Startup', keywords: 'startup boot autorun task manager', view: 'startup' },
  { id: 'page-debloat', title: 'Debloat', trail: 'Optimize / Debloat', keywords: 'telemetry tweaks privacy ads appx', view: 'debloat' },
  { id: 'page-effects', title: 'Visual effects', trail: 'System / Performance options', keywords: 'animations appearance performance options transparency', view: 'effects' },
  { id: 'page-power', title: 'Power plans', trail: 'System / Power', keywords: 'powercfg battery performance ultimate active', view: 'power' },
  { id: 'page-updates', title: 'Updates', trail: 'Activity / Updates', keywords: 'updater version check release', view: 'updater' },
  { id: 'page-audit', title: 'Audit log', trail: 'Activity / Audit', keywords: 'history log actions outcomes', view: 'audit' },
  { id: 'page-changelog', title: 'Changelog', trail: 'Activity / Changelog', keywords: "what's new release notes version", view: 'changelog' },
  { id: 'page-settings', title: 'Settings', trail: 'Workspace / Settings', keywords: 'preferences theme admin elevation data', view: 'settings' },
];

function bestScore(query: string, result: SearchResult): number {
  return Math.max(
    fuzzyScore(query, result.title) * 1.2,
    fuzzyScore(query, result.keywords),
    fuzzyScore(query, result.trail) * 0.8,
  ) as number;
}

export function CommandPalette({ open, onClose }: { open: boolean; onClose: () => void }) {
  const setView = useUiStore((s) => s.setView);
  const setPendingSearch = useUiStore((s) => s.setPendingSearch);
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);
  const [debloatItems, setDebloatItems] = useState<DebloatItem[]>([]);
  const [startup, setStartup] = useState<StartupEntry[]>([]);
  const [disks, setDisks] = useState<DiskInfo[]>([]);
  const inputRef = useRef<HTMLInputElement>(null);

  // Reset and pull the live sources whenever the palette opens.
  useEffect(() => {
    if (!open) return;
    setQuery('');
    setActive(0);
    inputRef.current?.focus();
    void invoke<DebloatItem[]>('debloat_list').then(setDebloatItems).catch(() => {});
    void invoke<StartupEntry[]>('startup_list').then(setStartup).catch(() => {});
    void invoke<DiskInfo[]>('list_disks').then(setDisks).catch(() => {});
  }, [open]);

  const everything = useMemo<SearchResult[]>(() => {
    const results: SearchResult[] = [...PAGES];
    for (const item of debloatItems) {
      results.push({
        id: `debloat-${item.id}`,
        title: item.name,
        trail: `Debloat / ${item.category}`,
        keywords: `${item.description} ${item.target ?? ''} ${item.recommendation}`,
        view: 'debloat',
        pendingSearch: item.name,
      });
    }
    for (const entry of startup) {
      results.push({
        id: `startup-${entry.id}`,
        title: entry.name,
        trail: 'Startup / ' + (entry.command.split('\\').pop() ?? entry.command),
        keywords: `${entry.command} ${entry.id}`,
        view: 'startup',
      });
    }
    for (const disk of disks) {
      results.push({
        id: `disk-${disk.id}`,
        title: `${disk.mount} ${disk.name}`,
        trail: 'Disks / volume',
        keywords: `${disk.fileSystem} ${disk.kind} ${disk.health.status}`,
        view: 'disks',
      });
    }
    return results;
  }, [debloatItems, startup, disks]);

  const results = useMemo(() => {
    return everything
      .map((result) => ({ result, score: bestScore(query, result) }))
      .filter((entry) => entry.score > 0)
      .sort((a, b) => b.score - a.score)
      .slice(0, 12)
      .map((entry) => entry.result);
  }, [everything, query]);

  useEffect(() => {
    setActive((current) => Math.min(current, Math.max(results.length - 1, 0)));
  }, [results.length]);

  if (!open) return null;

  const choose = (result: SearchResult | undefined) => {
    if (!result) return;
    setView(result.view);
    if (result.pendingSearch !== undefined) setPendingSearch(result.pendingSearch);
    onClose();
  };

  return (
    <div
      className="fixed inset-0 z-[60] flex items-start justify-center bg-black/55 px-4 pt-24 backdrop-blur-sm"
      role="presentation"
      onClick={onClose}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Search everything"
        className="panel glass animate-rise-in w-full max-w-xl overflow-hidden shadow-2xl"
        onClick={(event) => event.stopPropagation()}
      >
        <div className="flex items-center gap-2.5 border-b border-border px-4 py-3">
          <Search size={14} className="text-muted" aria-hidden />
          <input
            ref={inputRef}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'ArrowDown') {
                event.preventDefault();
                setActive((current) => Math.min(current + 1, results.length - 1));
              } else if (event.key === 'ArrowUp') {
                event.preventDefault();
                setActive((current) => Math.max(current - 1, 0));
              } else if (event.key === 'Enter') {
                event.preventDefault();
                choose(results[active]);
              } else if (event.key === 'Escape') {
                onClose();
              }
            }}
            placeholder="Search pages, tweaks, startup apps, disks…"
            aria-label="Search everything"
            className="flex-1 bg-transparent text-[13px] text-text outline-none placeholder:text-faint"
          />
          <kbd className="rounded border border-border px-1.5 py-0.5 text-[10px] text-faint">Esc</kbd>
        </div>
        <ul role="listbox" aria-label="Results" className="max-h-80 overflow-y-auto py-1">
          {results.length === 0 && (
            <li className="px-4 py-6 text-center text-[13px] text-muted">
              Nothing matches “{query}”.
            </li>
          )}
          {results.map((result, index) => (
            <li key={result.id} role="option" aria-selected={index === active}>
              <button
                type="button"
                onMouseEnter={() => setActive(index)}
                onClick={() => choose(result)}
                className={`flex w-full flex-col items-start gap-0.5 px-4 py-2 text-left transition-colors ${
                  index === active ? 'bg-surface-2' : ''
                }`}
              >
                <span className={`text-[13.5px] ${index === active ? 'text-accent' : 'text-text'}`}>
                  {result.title}
                </span>
                <span className="text-[11px] text-faint">{result.trail}</span>
              </button>
            </li>
          ))}
        </ul>
        <div className="flex items-center justify-between border-t border-border px-4 py-1.5 text-[10.5px] text-faint">
          <span>↑↓ to move · Enter to open</span>
          <span className="numeric">{results.length} results</span>
        </div>
      </div>
    </div>
  );
}
