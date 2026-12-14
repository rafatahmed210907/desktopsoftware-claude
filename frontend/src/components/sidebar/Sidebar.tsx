import {
  Activity,
  Gauge,
  HardDrive,
  ListChecks,
  Network,
  RefreshCw,
  Settings,
  Sparkles,
  Trash2,
} from 'lucide-react';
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
    caption: 'Activity',
    items: [
      { id: 'updater', label: 'Updates', icon: RefreshCw },
      { id: 'audit', label: 'Audit log', icon: ListChecks },
    ],
  },
];

export function Sidebar() {
  const view = useUiStore((s) => s.view);
  const setView = useUiStore((s) => s.setView);
  const expanded = useUiStore((s) => s.sidebarExpanded);
  const setExpanded = useUiStore((s) => s.setSidebarExpanded);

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
          'group relative flex items-center gap-3 rounded-lg px-3 py-2 text-left text-[13px] transition-colors duration-150',
          active
            ? 'bg-[rgb(var(--accent-rgb)/0.08)] text-accent'
            : 'text-muted hover:bg-surface-2 hover:text-text',
        )}
      >
        <span
          aria-hidden
          className={cn(
            'absolute left-0 top-1/2 h-3.5 w-[2px] -translate-y-1/2 rounded-full transition-opacity',
            active ? 'bg-accent opacity-100' : 'opacity-0',
          )}
        />
        <Icon size={16} className="shrink-0" aria-hidden />
        {expanded && <span className="truncate">{label}</span>}
      </button>
    );
  };

  return (
    <nav
      aria-label="Primary"
      onMouseEnter={() => setExpanded(true)}
      onMouseLeave={() => setExpanded(false)}
      onFocus={() => setExpanded(true)}
      className={cn(
        'relative z-10 flex h-full flex-col border-r border-border bg-surface px-2.5 py-4 transition-[width] duration-200 ease-out',
        expanded ? 'w-[228px]' : 'w-[64px]',
      )}
    >
      <div className="mb-4 flex items-center gap-3 px-2">
        <BrandMark size={20} />
        {expanded && (
          <span className="truncate text-[13px] font-semibold tracking-tight">All-in-One</span>
        )}
      </div>

      <div className="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto">
        {NAV_GROUPS.map((group) => (
          <div key={group.caption} className="flex flex-col gap-1">
            {expanded ? (
              <p className="label-caps mt-4 px-3 pb-1 first:mt-2">{group.caption}</p>
            ) : (
              <div className="divider mx-2 my-2" />
            )}
            {group.items.map(renderItem)}
          </div>
        ))}
      </div>

      <div className="mt-3 flex flex-col gap-1 border-t border-border pt-3">
        {renderItem({ id: 'settings', label: 'Settings', icon: Settings })}
        <div
          className={cn(
            'flex items-center justify-between px-3 pt-2 text-[10px] text-faint',
            !expanded && 'justify-center px-0',
          )}
        >
          {expanded && <span>v0.1.0</span>}
          <span className="flex items-center gap-1.5">
            <span className="h-1.5 w-1.5 rounded-full bg-good" aria-hidden />
            {expanded && 'live'}
          </span>
        </div>
      </div>
    </nav>
  );
}
