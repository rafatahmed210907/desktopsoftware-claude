import {
  Activity,
  ChevronDown,
  Eye,
  Gauge,
  HardDrive,
  History,
  ListChecks,
  Network,
  RefreshCw,
  Search,
  Settings,
  Sparkles,
  Trash2,
  Zap,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { ComponentType } from 'react';
import { cn } from '../../lib/cn';
import { useUiStore } from '../../stores/uiStore';
import type { ViewId } from '../../types/models';
import { BrandMark } from '../app-shell/TitleBar';

interface NavItem {
  id: ViewId;
  label: string;
  icon: ComponentType<{ size?: number; className?: string }>;
}

interface NavGroup {
  caption: string;
  items: NavItem[];
}

const NAV_GROUPS: NavGroup[] = [
  {
    caption: 'Overview',
    items: [
      { id: 'dashboard', label: 'Dashboard', icon: Gauge },
      { id: 'disks', label: 'Disks', icon: HardDrive },
      { id: 'network', label: 'Network', icon: Network },
    ],
  },
  {
    caption: 'Optimize',
    items: [
      { id: 'cleaner', label: 'Cleaner', icon: Trash2 },
      { id: 'startup', label: 'Startup', icon: Activity },
      { id: 'debloat', label: 'Debloat', icon: Sparkles },
    ],
  },
  {
    caption: 'System',
    items: [
      { id: 'effects', label: 'Visual effects', icon: Eye },
      { id: 'power', label: 'Power plans', icon: Zap },
    ],
  },
  {
    caption: 'Activity',
    items: [
      { id: 'updater', label: 'Updates', icon: RefreshCw },
      { id: 'audit', label: 'Audit log', icon: ListChecks },
      { id: 'changelog', label: 'Changelog', icon: History },
    ],
  },
];

/** Label that collapses to zero width with a fade, so width changes animate. */
function Collapsible({
  expanded,
  children,
  className,
}: {
  expanded: boolean;
  children: React.ReactNode;
  className?: string;
}) {
  return (
    <span
      className={cn(
        'truncate whitespace-nowrap transition-all duration-200 ease-out',
        expanded ? 'max-w-[160px] opacity-100' : 'max-w-0 opacity-0',
        className,
      )}
    >
      {children}
    </span>
  );
}

export function Sidebar({ onOpenSearch }: { onOpenSearch: () => void }) {
  const view = useUiStore((s) => s.view);
  const setView = useUiStore((s) => s.setView);
  const expanded = useUiStore((s) => s.sidebarExpanded);
  const setExpanded = useUiStore((s) => s.setSidebarExpanded);
  const [collapsedGroups, setCollapsedGroups] = useState<Set<string>>(new Set());

  // Auto-close 0.7 s after the pointer leaves, so it does not snap shut
  // while moving between the rail and a flyout.
  const closeTimer = useRef<number | null>(null);
  const cancelClose = () => {
    if (closeTimer.current !== null) {
      window.clearTimeout(closeTimer.current);
      closeTimer.current = null;
    }
  };
  const scheduleClose = () => {
    cancelClose();
    closeTimer.current = window.setTimeout(() => setExpanded(false), 700);
  };
  useEffect(() => cancelClose, []);

  const toggleGroup = (caption: string) => {
    setCollapsedGroups((current) => {
      const next = new Set(current);
      if (next.has(caption)) next.delete(caption);
      else next.add(caption);
      return next;
    });
  };

  const renderItem = ({ id, label, icon: Icon }: NavItem) => {
    const active = view === id;
    return (
      <button
        key={id}
        type="button"
        onClick={() => setView(id)}
        aria-current={active ? 'page' : undefined}
        title={label}
        className={cn(
          'group relative flex items-center rounded-lg py-2 text-left text-[13px] transition-colors duration-150',
          expanded ? 'gap-3 px-3' : 'justify-center px-0',
          active
            ? 'bg-[rgb(var(--accent-rgb)/0.08)] text-accent'
            : 'text-muted hover:bg-surface-2 hover:text-text',
        )}
      >
        <span
          aria-hidden
          className={cn(
            'absolute left-0 top-1/2 h-3.5 w-[2px] -translate-y-1/2 rounded-full transition-opacity',
            active ? 'glow-sm bg-accent opacity-100' : 'opacity-0',
          )}
        />
        <Icon size={16} className="shrink-0" aria-hidden />
        <Collapsible expanded={expanded}>{label}</Collapsible>
      </button>
    );
  };

  return (
    <nav
      aria-label="Primary"
      onMouseEnter={() => {
        cancelClose();
        setExpanded(true);
      }}
      onMouseLeave={scheduleClose}
      onFocus={() => {
        cancelClose();
        setExpanded(true);
      }}
      className={cn(
        'relative z-10 flex h-full flex-col border-r border-border bg-surface px-2.5 py-4 transition-[width] duration-200 ease-out',
        expanded ? 'w-[228px]' : 'w-[64px]',
      )}
    >
      <div
        className={cn(
          'mb-3 flex items-center transition-all duration-200',
          expanded ? 'gap-3 px-2' : 'justify-center px-0',
        )}
      >
        <BrandMark size={20} />
        <Collapsible expanded={expanded} className="text-[13px] font-semibold tracking-tight">
          All-in-One
        </Collapsible>
      </div>

      {/* Global search lives in the sidebar, not the title bar. */}
      <button
        type="button"
        onClick={onOpenSearch}
        title="Search everything (Ctrl+K)"
        aria-label="Search everything"
        className={cn(
          'mb-2 flex items-center rounded-lg border border-border bg-[rgb(255_255_255_/_0.02)] text-[12px] text-faint transition-colors hover:border-[var(--border-strong)] hover:text-muted',
          expanded ? 'w-full gap-2 px-2.5 py-1.5' : 'h-8 w-8 justify-center self-center',
        )}
      >
        <Search size={12} aria-hidden className="shrink-0" />
        <Collapsible expanded={expanded}>Search…</Collapsible>
        {expanded && (
          <kbd className="ml-auto rounded border border-border px-1 text-[10px]">Ctrl K</kbd>
        )}
      </button>

      <div className="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto overflow-x-hidden">
        {NAV_GROUPS.map((group) => {
          const collapsed = collapsedGroups.has(group.caption);
          return (
            <div key={group.caption} className="flex flex-col gap-0.5">
              {expanded ? (
                <button
                  type="button"
                  onClick={() => toggleGroup(group.caption)}
                  aria-expanded={!collapsed}
                  className="mt-3 flex items-center justify-between rounded-md px-3 py-1 text-faint transition-colors hover:text-muted"
                >
                  <span className="label-caps">{group.caption}</span>
                  <ChevronDown
                    size={10}
                    aria-hidden
                    className={cn('transition-transform duration-150', collapsed && '-rotate-90')}
                  />
                </button>
              ) : (
                <div className="divider mx-2 my-2" />
              )}
              <div
                className={cn(
                  'flex flex-col gap-0.5 overflow-hidden transition-all duration-200',
                  collapsed && expanded ? 'max-h-0 opacity-0' : 'max-h-96 opacity-100',
                )}
              >
                {group.items.map(renderItem)}
              </div>
            </div>
          );
        })}
      </div>

      <div className="mt-3 flex flex-col gap-1 border-t border-border pt-3">
        {renderItem({ id: 'settings', label: 'Settings', icon: Settings })}
        <div
          className={cn(
            'flex items-center px-3 pt-2 text-[11px] text-faint transition-all duration-200',
            expanded ? 'justify-between' : 'justify-center px-0',
          )}
        >
          <Collapsible expanded={expanded}>v1.0.1</Collapsible>
          <span className="flex items-center gap-1.5">
            <span className="glow-dot h-1.5 w-1.5 rounded-full bg-good" aria-hidden />
            <Collapsible expanded={expanded}>live</Collapsible>
          </span>
        </div>
      </div>
    </nav>
  );
}
