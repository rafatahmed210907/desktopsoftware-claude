import {
  Activity,
  Brush,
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

interface NavItem {
  id: ViewId;
  label: string;
  icon: ComponentType<{ size?: number; className?: string }>;
}

const NAV_ITEMS: NavItem[] = [
  { id: 'dashboard', label: 'Dashboard', icon: Gauge },
  { id: 'disks', label: 'Disks', icon: HardDrive },
  { id: 'network', label: 'Network', icon: Network },
  { id: 'cleaner', label: 'Cleaner', icon: Trash2 },
  { id: 'startup', label: 'Startup', icon: Activity },
  { id: 'debloat', label: 'Debloat', icon: Sparkles },
  { id: 'updater', label: 'Updates', icon: RefreshCw },
  { id: 'audit', label: 'Audit log', icon: ListChecks },
  { id: 'settings', label: 'Settings', icon: Settings },
];

export function Sidebar() {
  const view = useUiStore((s) => s.view);
  const setView = useUiStore((s) => s.setView);
  const expanded = useUiStore((s) => s.sidebarExpanded);
  const setExpanded = useUiStore((s) => s.setSidebarExpanded);

  return (
    <nav
      aria-label="Primary"
      onMouseEnter={() => setExpanded(true)}
      onMouseLeave={() => setExpanded(false)}
      onFocus={() => setExpanded(true)}
      className={cn(
        'glass flex h-full flex-col gap-1 border-r border-border bg-surface px-2 py-3 transition-[width] duration-200 ease-out',
        expanded ? 'w-60' : 'w-[72px]',
      )}
    >
      <div className="mb-2 flex items-center gap-3 px-2 py-2">
        <Brush size={22} className="shrink-0 text-accent" aria-hidden />
        {expanded && <span className="truncate font-semibold">All-in-One</span>}
      </div>
      {NAV_ITEMS.map(({ id, label, icon: Icon }) => {
        const active = view === id;
        return (
          <button
            key={id}
            type="button"
            onClick={() => setView(id)}
            aria-current={active ? 'page' : undefined}
            title={label}
            className={cn(
              'group flex items-center gap-3 rounded-xl px-3 py-2.5 text-left text-sm transition-colors duration-150',
              active
                ? 'bg-[rgb(var(--accent-rgb)/0.16)] text-accent'
                : 'text-muted hover:bg-surface-2 hover:text-text',
            )}
          >
            <Icon size={20} className="shrink-0" aria-hidden />
            {expanded && <span className="truncate">{label}</span>}
          </button>
        );
      })}
    </nav>
  );
}
