import {
  Activity,
  ArchiveRestore,
  Gamepad2,
  Radar,
  Stethoscope,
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

export type RouteGroup = 'home' | 'monitor' | 'storage' | 'clean' | 'optimize' | 'activity' | 'booster' | 'care' | 'system';

/** The two halves of the app; each has its own sidebar. Settings is shared. */
export type AppMode = 'utility' | 'drivers';

export interface RouteDef {
  id: ViewId;
  /** Sidebar the page belongs to; 'shared' pages (Settings) keep the current one. */
  mode: AppMode | 'shared';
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
  booster: 'Driver Booster',
  care: 'Care',
  system: 'System',
};

/** Sidebar order of the groups (system = Settings, pinned to the bottom). */
export const GROUP_ORDER: RouteGroup[] = ['home', 'monitor', 'storage', 'clean', 'optimize', 'activity'];

/** Sidebar order of the Driver Booster groups. */
export const DRIVER_GROUP_ORDER: RouteGroup[] = ['booster', 'care'];

/** Page each mode opens on when you switch to it the first time. */
export const MODE_HOME: Record<AppMode, ViewId> = { utility: 'dashboard', drivers: 'driverScan' };

// Pages are code-split: each loads the first time it is opened.
const named = <K extends string>(loader: () => Promise<Record<K, ComponentType>>, key: K) =>
  lazy(() => loader().then((module) => ({ default: module[key] })));

export const ROUTES: RouteDef[] = [
  {
    id: 'dashboard', mode: 'utility', label: 'Dashboard', group: 'home', icon: LayoutGrid,
    lead: 'Welcome back.', sub: "Here's how your PC is doing.",
    keywords: 'home overview health score',
    page: named(() => import('../dashboard/DashboardPage'), 'DashboardPage'),
  },
  {
    id: 'performance', mode: 'utility', label: 'Performance', group: 'monitor', icon: Gauge,
    lead: 'Performance.', sub: 'CPU, memory, GPU and network, live.',
    keywords: 'cpu ram memory gpu network throughput charts history',
    page: named(() => import('../performance/PerformancePage'), 'PerformancePage'),
  },
  {
    id: 'overlay', mode: 'utility', label: 'Overlay', group: 'monitor', icon: Activity,
    lead: 'Overlay.', sub: 'Live stats on top of games and apps.',
    keywords: 'fps hud osd in-game overlay statistics afterburner gpu temperature alt+w',
    page: named(() => import('../overlay/OverlayPage'), 'OverlayPage'),
  },
  {
    id: 'processes', mode: 'utility', label: 'Processes', group: 'monitor', icon: Boxes,
    lead: 'Processes.', sub: "What's running and what it costs.",
    keywords: 'task manager kill end task priority apps',
    page: named(() => import('../monitor/ProcessesPage'), 'ProcessesPage'),
  },
  {
    id: 'services', mode: 'utility', label: 'Services', group: 'monitor', icon: Cog,
    lead: 'Services.', sub: 'Windows services, start types and status.',
    keywords: 'services.msc start stop disable automatic manual',
    page: named(() => import('../monitor/ServicesPage'), 'ServicesPage'),
  },
  {
    id: 'disks', mode: 'utility', label: 'Disks & health', group: 'storage', icon: HardDrive,
    lead: 'Disks.', sub: 'Capacity and SMART health for every drive.',
    keywords: 'storage smart health drives ssd hdd explorer folders',
    page: named(() => import('../disks/DisksPage'), 'DisksPage'),
  },
  {
    id: 'analyzer', mode: 'utility', label: 'Space analyzer', group: 'storage', icon: FolderTree,
    lead: 'Space analyzer.', sub: 'See what fills your drives.',
    keywords: 'treemap folder size explorer right click',
    page: named(() => import('../analyzer/AnalyzerPage'), 'AnalyzerPage'),
  },
  {
    id: 'largefiles', mode: 'utility', label: 'Large & duplicates', group: 'storage', icon: Copy,
    lead: 'Large & duplicate files.', sub: 'Reclaim space from copies and giants.',
    keywords: 'duplicate finder big files hash',
    page: named(() => import('../analyzer/LargeFilesPage'), 'LargeFilesPage'),
  },
  {
    id: 'cleaner', mode: 'utility', label: 'Cleaner', group: 'clean', icon: Trash2,
    lead: 'Cleaner.', sub: 'Reclaim space. Every file is quarantined first.',
    keywords: 'clean temp prefetch recycle bin junk cache',
    page: named(() => import('../cleaner/CleanerPage'), 'CleanerPage'),
  },
  {
    id: 'quarantine', mode: 'utility', label: 'Quarantine', group: 'clean', icon: ShieldCheck,
    lead: 'Quarantine.', sub: 'Cleaned files, kept 30 days for restore.',
    keywords: 'restore undo deleted files',
    page: named(() => import('../quarantine/QuarantinePage'), 'QuarantinePage'),
  },
  {
    id: 'debloat', mode: 'utility', label: 'Debloat', group: 'optimize', icon: Sparkles,
    lead: 'Debloat.', sub: 'Trim features and telemetry. Reversible.',
    keywords: 'telemetry tweaks privacy ads appx copilot widgets',
    page: named(() => import('../debloat/DebloatPage'), 'DebloatPage'),
  },
  {
    id: 'startup', mode: 'utility', label: 'Startup', group: 'optimize', icon: Activity,
    lead: 'Startup.', sub: 'What launches with Windows.',
    keywords: 'startup boot autorun run keys',
    page: named(() => import('../startup/StartupPage'), 'StartupPage'),
  },
  {
    id: 'power', mode: 'utility', label: 'Power plans', group: 'optimize', icon: Zap,
    lead: 'Power plans.', sub: 'Pick a plan and keep it active.',
    keywords: 'powercfg battery performance ultimate',
    page: named(() => import('../power/PowerPage'), 'PowerPage'),
  },
  {
    id: 'effects', mode: 'utility', label: 'Visual effects', group: 'optimize', icon: Eye,
    lead: 'Visual effects.', sub: "Windows' Performance Options, live.",
    keywords: 'animations appearance performance options transparency',
    page: named(() => import('../effects/VisualEffectsPage'), 'VisualEffectsPage'),
  },
  {
    id: 'notifications', mode: 'utility', label: 'Notifications', group: 'activity', icon: Bell,
    lead: 'Notifications.', sub: 'Everything the utility did for you.',
    keywords: 'jobs history undo alerts',
    page: named(() => import('../notifications/NotificationsPage'), 'NotificationsPage'),
  },
  {
    id: 'audit', mode: 'utility', label: 'Audit log', group: 'activity', icon: ListChecks,
    lead: 'Audit log.', sub: 'Every privileged action, recorded.',
    keywords: 'history log actions outcomes',
    page: named(() => import('../audit/AuditPage'), 'AuditPage'),
  },
  {
    id: 'updater', mode: 'utility', label: 'Updates', group: 'activity', icon: RefreshCw,
    lead: 'Updates.', sub: 'Keep the utility current.',
    keywords: 'updater version check release',
    page: named(() => import('../updater/UpdaterPage'), 'UpdaterPage'),
  },
  {
    id: 'changelog', mode: 'utility', label: 'Changelog', group: 'activity', icon: History,
    lead: 'Changelog.', sub: 'What shipped, newest first.',
    keywords: "what's new release notes version",
    page: named(() => import('../changelog/ChangelogPage'), 'ChangelogPage'),
  },
  {
    id: 'driverScan', mode: 'drivers', label: 'Scan', group: 'booster', icon: Radar,
    lead: 'Driver Booster.', sub: 'Find outdated, missing and broken drivers.',
    keywords: 'driver update outdated missing scan windows update whql gpu audio network',
    page: named(() => import('../drivers/DriverScanPage'), 'DriverScanPage'),
  },
  {
    id: 'driverComponents', mode: 'drivers', label: 'Game components', group: 'booster', icon: Gamepad2,
    lead: 'Game components.', sub: 'DirectX, Visual C++, .NET, XNA and more.',
    keywords: 'directx vcredist visual c++ redistributable dotnet xna openal physx vulkan game dll',
    page: named(() => import('../drivers/GameComponentsPage'), 'GameComponentsPage'),
  },
  {
    id: 'driverBackup', mode: 'drivers', label: 'Backup & restore', group: 'care', icon: ArchiveRestore,
    lead: 'Backup & restore.', sub: 'Keep a copy of every driver.',
    keywords: 'driver backup restore export pnputil rollback',
    page: named(() => import('../drivers/DriverBackupPage'), 'DriverBackupPage'),
  },
  {
    id: 'driverTools', mode: 'drivers', label: 'Fix tools', group: 'care', icon: Stethoscope,
    lead: 'Fix tools.', sub: 'One-click repairs for common hardware problems.',
    keywords: 'fix no sound network failure device error invalid ghost devices resolution system information',
    page: named(() => import('../drivers/DriverToolsPage'), 'DriverToolsPage'),
  },
  {
    id: 'driverHistory', mode: 'drivers', label: 'History', group: 'care', icon: History,
    lead: 'Driver history.', sub: 'Every update, backup and fix, with rollback.',
    keywords: 'driver update history rollback undo',
    page: named(() => import('../drivers/DriverHistoryPage'), 'DriverHistoryPage'),
  },
  {
    id: 'settings', mode: 'shared', label: 'Settings', group: 'system', icon: Wrench,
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
