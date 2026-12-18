import { AnimatePresence, MotionConfig, motion } from 'motion/react';
import { Suspense, useEffect, useState } from 'react';
import { Sidebar } from './components/sidebar/Sidebar';
import { TitleBar } from './components/app-shell/TitleBar';
import { BootLoader } from './components/feedback/BootLoader';
import { CommandPalette } from './components/search/CommandPalette';
import { Toaster } from './components/notifications/Toaster';
import { ChangeReview } from './components/changes/ChangeReview';
import { ComingSoon } from './components/app-shell/ComingSoon';
import { PageFallback } from './components/app-shell/PageFallback';
import { GROUP_LABEL, routeFor } from './components/app-shell/routes';
import { LiquidFilter } from './components/ui/LiquidFilter';
import { UpdatePrompt } from './components/updater/UpdatePrompt';
import { WhatsNew } from './components/updater/WhatsNew';
import { useJobEvents } from './lib/useJobEvents';
import { useAppearance } from './lib/appearance';
import { invoke } from './lib/bridge';
import { page, reducedMotionFor } from './lib/motion';
import { SNAPSHOT_EVENT, onBackendEvent } from './lib/events';
import { useMetricsStore } from './stores/metricsStore';
import { useSettingsStore } from './stores/settingsStore';
import { useUiStore } from './stores/uiStore';
import type { SystemSnapshot } from './types/metrics';
import type { ReadyInfo, ViewId } from './types/models';

export function App() {
  const [ready, setReady] = useState<ReadyInfo | null>(null);
  const [minBootDone, setMinBootDone] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const view = useUiStore((s) => s.view);
  const settings = useSettingsStore((s) => s.settings);
  const loadSettings = useSettingsStore((s) => s.load);
  const pushSnapshot = useMetricsStore((s) => s.push);
  const goBack = useUiStore((s) => s.goBack);
  const goForward = useUiStore((s) => s.goForward);

  useJobEvents();

  // Dev-only hook for driving the UI from browser tooling.
  useEffect(() => {
    if (!import.meta.env.DEV) return;
    (window as unknown as Record<string, unknown>).__aioNavigate = (view: ViewId) => useUiStore.getState().navigate(view);
  }, []);

  // Back/forward like a browser: Alt+Left/Right and the mouse side buttons.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!event.altKey) return;
      if (event.key === 'ArrowLeft') {
        event.preventDefault();
        goBack();
      } else if (event.key === 'ArrowRight') {
        event.preventDefault();
        goForward();
      }
    };
    const onMouse = (event: MouseEvent) => {
      if (event.button === 3) {
        event.preventDefault();
        goBack();
      } else if (event.button === 4) {
        event.preventDefault();
        goForward();
      }
    };
    window.addEventListener('keydown', onKey);
    window.addEventListener('mouseup', onMouse);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('mouseup', onMouse);
    };
  }, [goBack, goForward]);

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

  const resolvedMode = useAppearance(settings);

  if (!ready || !settings || !minBootDone) {
    return <BootLoader />;
  }

  const route = routeFor(view);
  const Page = route.page;

  return (
    <MotionConfig reducedMotion={reducedMotionFor(settings.motionLevel)}>
      <div className="relative flex h-full flex-col">
        <div className="app-backdrop" aria-hidden />
        <LiquidFilter />
        <TitleBar onOpenSearch={() => setSearchOpen(true)} resolvedMode={resolvedMode} />
        <div className="relative z-10 flex min-h-0 flex-1">
          <Sidebar />
          <main className="min-w-0 flex-1 overflow-auto pb-8 pl-4 pr-7 pt-3">
            <AnimatePresence mode="wait" initial={false}>
              <motion.div key={view} variants={page} initial="initial" animate="enter" exit="exit" className="flex flex-col gap-4">
                <header className="mb-1 flex flex-col gap-1.5">
                  <p className="label-caps">{GROUP_LABEL[route.group]}</p>
                  <h1 className="display-title">
                    {route.lead} <span className="sub">{route.sub}</span>
                  </h1>
                </header>
                <Suspense fallback={<PageFallback />}>{Page ? <Page /> : <ComingSoon route={route} />}</Suspense>
              </motion.div>
            </AnimatePresence>
          </main>
        </div>
        <CommandPalette open={searchOpen} onClose={() => setSearchOpen(false)} />
        <Toaster />
        <ChangeReview />
        <UpdatePrompt />
        <WhatsNew version={ready.version} />
      </div>
    </MotionConfig>
  );
}
