import {
  Activity,
  Bell,
  Boxes,
  Cog,
  Copy,
  Eye,
  FolderTree,
  Gauge,
  HardDrive,
  History,
  LayoutGrid,
  ListChecks,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Trash2,
  Wrench,
  Zap,
} from 'lucide-react';
import { lazy } from 'react';
import type { ComponentType, LazyExoticComponent } from 'react';
import type { ViewId } from '../../types/models';

export type NavIcon = ComponentType<{ size?: number; className?: string; strokeWidth?: number; 'aria-hidden'?: boolean }>;

export type RouteGroup = 'home' | 'monitor' | 'storage' | 'clean' | 'optimize' | 'activity' | 'system';

export interface RouteDef {
  id: ViewId;
  label: string;
  group: RouteGroup;
  icon: NavIcon;
  /** Page heading: bold lead + muted continuation. */
  lead: string;
  sub: string;
  /** Extra words the command palette matches on. */
  keywords: string;
  /** Lazily loaded page; absent while the page is still being built. */
  page?: LazyExoticComponent<ComponentType>;
  /** What the unfinished page will do, shown in its preview state. */
  soon?: string;
  /** Existing page that covers part of an unfinished one. */
  meanwhile?: ViewId;
}

export const GROUP_LABEL: Record<RouteGroup, string> = {
  home: 'Home',
  monitor: 'Monitor',
  storage: 'Storage',
  clean: 'Clean',
  optimize: 'Optimize',
  activity: 'Activity',
  system: 'System',
};

/** Sidebar order of the groups (system = Settings, pinned to the bottom). */
export const GROUP_ORDER: RouteGroup[] = ['home', 'monitor', 'storage', 'clean', 'optimize', 'activity'];

// Pages are code-split: each loads the first time it is opened.
const named = <K extends string>(loader: () => Promise<Record<K, ComponentType>>, key: K) =>
  lazy(() => loader().then((module) => ({ default: module[key] })));

export const ROUTES: RouteDef[] = [
  {
    id: 'dashboard', label: 'Dashboard', group: 'home', icon: LayoutGrid,
    lead: 'Welcome back.', sub: "Here's how your PC is doing.",
    keywords: 'home overview health score',
    page: named(() => import('../dashboard/DashboardPage'), 'DashboardPage'),
  },
  {
    id: 'performance', label: 'Performance', group: 'monitor', icon: Gauge,
    lead: 'Performance.', sub: 'CPU, memory, GPU and network, live.',
    keywords: 'cpu ram memory gpu network throughput charts history',
    page: named(() => import('../performance/PerformancePage'), 'PerformancePage'),
  },
  {
    id: 'processes', label: 'Processes', group: 'monitor', icon: Boxes,
    lead: 'Processes.', sub: "What's running and what it costs.",
    keywords: 'task manager kill end task priority apps',
    page: named(() => import('../monitor/ProcessesPage'), 'ProcessesPage'),
  },
  {
    id: 'services', label: 'Services', group: 'monitor', icon: Cog,
    lead: 'Services.', sub: 'Windows services, start types and status.',
    keywords: 'services.msc start stop disable automatic manual',
    page: named(() => import('../monitor/ServicesPage'), 'ServicesPage'),
  },
  {
    id: 'disks', label: 'Disks & health', group: 'storage', icon: HardDrive,
    lead: 'Disks.', sub: 'Capacity and SMART health for every drive.',
    keywords: 'storage smart health drives ssd hdd explorer folders',
    page: named(() => import('../disks/DisksPage'), 'DisksPage'),
  },
  {
    id: 'analyzer', label: 'Space analyzer', group: 'storage', icon: FolderTree,
    lead: 'Space analyzer.', sub: 'See what fills your drives.',
    keywords: 'treemap folder size explorer right click',
    page: named(() => import('../analyzer/AnalyzerPage'), 'AnalyzerPage'),
  },
  {
    id: 'largefiles', label: 'Large & duplicates', group: 'storage', icon: Copy,
    lead: 'Large & duplicate files.', sub: 'Reclaim space from copies and giants.',
    keywords: 'duplicate finder big files hash',
    page: named(() => import('../analyzer/LargeFilesPage'), 'LargeFilesPage'),
  },
  {
    id: 'cleaner', label: 'Cleaner', group: 'clean', icon: Trash2,
    lead: 'Cleaner.', sub: 'Reclaim space. Every file is quarantined first.',
    keywords: 'clean temp prefetch recycle bin junk cache',
    page: named(() => import('../cleaner/CleanerPage'), 'CleanerPage'),
  },
  {
    id: 'quarantine', label: 'Quarantine', group: 'clean', icon: ShieldCheck,
    lead: 'Quarantine.', sub: 'Cleaned files, kept 30 days for restore.',
    keywords: 'restore undo deleted files',
    page: named(() => import('../quarantine/QuarantinePage'), 'QuarantinePage'),
  },
  {
    id: 'debloat', label: 'Debloat', group: 'optimize', icon: Sparkles,
    lead: 'Debloat.', sub: 'Trim features and telemetry. Reversible.',
    keywords: 'telemetry tweaks privacy ads appx copilot widgets',
    page: named(() => import('../debloat/DebloatPage'), 'DebloatPage'),
  },
  {
    id: 'startup', label: 'Startup', group: 'optimize', icon: Activity,
    lead: 'Startup.', sub: 'What launches with Windows.',
    keywords: 'startup boot autorun run keys',
    page: named(() => import('../startup/StartupPage'), 'StartupPage'),
  },
  {
    id: 'power', label: 'Power plans', group: 'optimize', icon: Zap,
    lead: 'Power plans.', sub: 'Pick a plan and keep it active.',
    keywords: 'powercfg battery performance ultimate',
    page: named(() => import('../power/PowerPage'), 'PowerPage'),
  },
  {
    id: 'effects', label: 'Visual effects', group: 'optimize', icon: Eye,
    lead: 'Visual effects.', sub: "Windows' Performance Options, live.",
    keywords: 'animations appearance performance options transparency',
    page: named(() => import('../effects/VisualEffectsPage'), 'VisualEffectsPage'),
  },
  {
    id: 'notifications', label: 'Notifications', group: 'activity', icon: Bell,
    lead: 'Notifications.', sub: 'Everything the utility did for you.',
    keywords: 'jobs history undo alerts',
    page: named(() => import('../notifications/NotificationsPage'), 'NotificationsPage'),
  },
  {
    id: 'audit', label: 'Audit log', group: 'activity', icon: ListChecks,
    lead: 'Audit log.', sub: 'Every privileged action, recorded.',
    keywords: 'history log actions outcomes',
    page: named(() => import('../audit/AuditPage'), 'AuditPage'),
  },
  {
    id: 'updater', label: 'Updates', group: 'activity', icon: RefreshCw,
    lead: 'Updates.', sub: 'Keep the utility current.',
    keywords: 'updater version check release',
    page: named(() => import('../updater/UpdaterPage'), 'UpdaterPage'),
  },
  {
    id: 'changelog', label: 'Changelog', group: 'activity', icon: History,
    lead: 'Changelog.', sub: 'What shipped, newest first.',
    keywords: "what's new release notes version",
    page: named(() => import('../changelog/ChangelogPage'), 'ChangelogPage'),
  },
  {
    id: 'settings', label: 'Settings', group: 'system', icon: Wrench,
    lead: 'Settings.', sub: 'Preferences and appearance.',
    keywords: 'preferences theme accent dark light admin elevation',
    page: named(() => import('../settings/SettingsPage'), 'SettingsPage'),
  },
];

const BY_ID = new Map(ROUTES.map((route) => [route.id, route]));

export function routeFor(id: ViewId): RouteDef {
  const route = BY_ID.get(id);
  if (!route) throw new Error(`Unknown view: ${id}`);
  return route;
}
