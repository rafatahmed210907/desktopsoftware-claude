import { useEffect, useState } from 'react';
import { Sidebar } from './components/sidebar/Sidebar';
import { TitleBar } from './components/app-shell/TitleBar';
import { BootLoader } from './components/feedback/BootLoader';
import { DashboardPage } from './components/dashboard/DashboardPage';
import { CleanerPage } from './components/cleaner/CleanerPage';
import { StartupPage } from './components/startup/StartupPage';
import { AuditPage } from './components/audit/AuditPage';
import { DebloatPage } from './components/debloat/DebloatPage';
import { UpdaterPage } from './components/updater/UpdaterPage';
import { DisksPage } from './components/disks/DisksPage';
import { VisualEffectsPage } from './components/effects/VisualEffectsPage';
import { PowerPage } from './components/power/PowerPage';
import { ChangelogPage } from './components/changelog/ChangelogPage';
import { CommandPalette } from './components/search/CommandPalette';
import { PlaceholderPage, SettingsPage } from './components/settings/SettingsPage';
import { Toaster } from './components/notifications/Toaster';
import { ChangeReview } from './components/changes/ChangeReview';
import { invoke } from './lib/bridge';
import { SNAPSHOT_EVENT, onBackendEvent } from './lib/events';
import { useMetricsStore } from './stores/metricsStore';
import { useSettingsStore } from './stores/settingsStore';
import { useUiStore } from './stores/uiStore';
import type { SystemSnapshot } from './types/metrics';
import type { ReadyInfo } from './types/models';

/** Display heading per view: a bold lead and a muted continuation. */
const VIEW_HEADINGS: Record<string, { lead: string; sub: string }> = {
  dashboard: { lead: 'Welcome back.', sub: "How's your PC running today?" },
  disks: { lead: 'Disks.', sub: 'Storage health, space and the file explorer.' },
  network: { lead: 'Network.', sub: 'Throughput history for this session.' },
  cleaner: { lead: 'Cleaner.', sub: 'Reclaim space - every file is quarantined first.' },
  startup: { lead: 'Startup.', sub: 'What launches with Windows, fully under control.' },
  debloat: { lead: 'Debloat.', sub: 'Trim features and telemetry. Per user, reversible.' },
  effects: { lead: 'Visual effects.', sub: 'The live Performance Options of Windows.' },
  power: { lead: 'Power plans.', sub: 'Pick a plan and keep it active.' },
  updater: { lead: 'Updates.', sub: 'Keep the utility current.' },
  audit: { lead: 'Audit log.', sub: 'Every privileged action, recorded.' },
  changelog: { lead: 'Changelog.', sub: 'What shipped, newest first.' },
  settings: { lead: 'Settings.', sub: 'Preferences and appearance.' },
};

const KNOWN_VIEWS = [
  'dashboard',
  'disks',
  'cleaner',
  'startup',
  'audit',
  'debloat',
  'effects',
  'power',
  'updater',
  'changelog',
  'settings',
];

export function App() {
  const [ready, setReady] = useState<ReadyInfo | null>(null);
  const [minBootDone, setMinBootDone] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const view = useUiStore((s) => s.view);
  const settings = useSettingsStore((s) => s.settings);
  const loadSettings = useSettingsStore((s) => s.load);
  const pushSnapshot = useMetricsStore((s) => s.push);

  useEffect(() => {
    const started = performance.now();
    void invoke<ReadyInfo>('app_ready').then(setReady);
    void loadSettings();
    const timer = window.setTimeout(() => setMinBootDone(true), Math.max(0, 350 - (performance.now() - started)));
    return () => window.clearTimeout(timer);
  }, [loadSettings]);

  // Ctrl+K opens the global search from anywhere.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.ctrlKey && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        setSearchOpen((open) => !open);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  // Live metrics arrive as backend events; keep the ring buffers updated.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void onBackendEvent<SystemSnapshot>(SNAPSHOT_EVENT, pushSnapshot).then((fn) => {
      if (cancelled) fn();
      else unlisten = fn;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [pushSnapshot]);

  useEffect(() => {
    if (settings) {
      document.documentElement.dataset.theme = settings.theme;
      document.documentElement.dataset.reduceMotion = String(settings.reduceMotion);
    }
  }, [settings]);

  if (!ready || !settings || !minBootDone) {
    return <BootLoader />;
  }

  const heading = VIEW_HEADINGS[view] ?? { lead: 'Workspace.', sub: '' };

  return (
    <div className="relative flex h-full flex-col" style={{ background: 'var(--glow), var(--bg)' }}>
      <div className="starfield" aria-hidden />
      <TitleBar />
      <div className="relative z-10 flex min-h-0 flex-1">
        <Sidebar onOpenSearch={() => setSearchOpen(true)} />
        <main className="min-w-0 flex-1 overflow-auto px-7 py-6">
          <header key={`${view}-heading`} className="animate-fade-in mb-6 flex flex-col gap-2">
            <p className="label-caps">{view === 'dashboard' ? 'Home' : 'Workspace'}</p>
            <h1 className="display-title">
              {heading.lead} {heading.sub && <span className="sub">{heading.sub}</span>}
            </h1>
          </header>
          <div key={view} className="animate-fade-in flex flex-col gap-4">
            {view === 'dashboard' && <DashboardPage />}
            {view === 'disks' && <DisksPage />}
            {view === 'cleaner' && <CleanerPage />}
            {view === 'startup' && <StartupPage />}
            {view === 'audit' && <AuditPage />}
            {view === 'debloat' && <DebloatPage />}
            {view === 'effects' && <VisualEffectsPage />}
            {view === 'power' && <PowerPage />}
            {view === 'updater' && <UpdaterPage />}
            {view === 'changelog' && <ChangelogPage />}
            {view === 'settings' && <SettingsPage />}
            {!KNOWN_VIEWS.includes(view) && <PlaceholderPage view={view} />}
          </div>
        </main>
      </div>
      <CommandPalette open={searchOpen} onClose={() => setSearchOpen(false)} />
      <Toaster />
      <ChangeReview />
    </div>
  );
}
