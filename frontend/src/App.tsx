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
import { DiskPanel } from './components/dashboard/DiskPanel';
import { PlaceholderPage, SettingsPage } from './components/settings/SettingsPage';
import { invoke } from './lib/bridge';
import { SNAPSHOT_EVENT, onBackendEvent } from './lib/events';
import { useMetricsStore } from './stores/metricsStore';
import { useSettingsStore } from './stores/settingsStore';
import { useUiStore } from './stores/uiStore';
import type { SystemSnapshot } from './types/metrics';
import type { ReadyInfo } from './types/models';

export function App() {
  const [ready, setReady] = useState<ReadyInfo | null>(null);
  const [minBootDone, setMinBootDone] = useState(false);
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

  return (
    <div className="flex h-full flex-col" style={{ background: 'var(--glow), var(--bg)' }}>
      <TitleBar />
      <div className="flex min-h-0 flex-1">
        <Sidebar />
        <main className="min-w-0 flex-1 overflow-auto p-6">
          <h1 className="mb-5 text-xl font-semibold capitalize">{view}</h1>
          <div key={view} className="animate-fade-in flex flex-col gap-4">
            {view === 'dashboard' && (
              <>
                <DashboardPage />
                <div className="grid grid-cols-1 gap-4 xl:grid-cols-3">
                  <div className="xl:col-span-2" />
                  <DiskPanel />
                </div>
              </>
            )}
            {view === 'cleaner' && <CleanerPage />}
            {view === 'startup' && <StartupPage />}
            {view === 'audit' && <AuditPage />}
            {view === 'debloat' && <DebloatPage />}
            {view === 'updater' && <UpdaterPage />}
            {view === 'settings' && <SettingsPage />}
            {!['dashboard', 'cleaner', 'startup', 'audit', 'debloat', 'updater', 'settings'].includes(view) && (
              <PlaceholderPage view={view} />
            )}
          </div>
        </main>
      </div>
    </div>
  );
}
