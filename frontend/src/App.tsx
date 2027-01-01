import { AnimatePresence, MotionConfig, motion } from 'motion/react';
import { Suspense, useEffect, useRef, useState } from 'react';
import { Sidebar } from './components/sidebar/Sidebar';
import { TitleBar } from './components/app-shell/TitleBar';
import { BootLoader } from './components/feedback/BootLoader';
import { CommandPalette } from './components/search/CommandPalette';
import { Toaster } from './components/notifications/Toaster';
import { ChangeReview } from './components/changes/ChangeReview';
import { ComingSoon } from './components/app-shell/ComingSoon';
import { DriverPreviewNotice } from './components/drivers/DriverPreviewNotice';
import { PageFallback } from './components/app-shell/PageFallback';
import { GROUP_LABEL, routeFor } from './components/app-shell/routes';
import { MovedHere } from './components/ui/MovedHere';
import { WallpaperLayer } from './components/app-shell/WallpaperLayer';
import { UpdatePrompt } from './components/updater/UpdatePrompt';
import { WidgetsAreOn } from './components/widgets/WidgetsAreOn';
import { WhatsNew } from './components/updater/WhatsNew';
import { useJobEvents } from './lib/useJobEvents';
import { useAppearance, usePreviewSettings } from './lib/appearance';
import { invoke, sampleDriverData, usingMockBridge } from './lib/bridge';
import { messageOf } from './lib/errors';
import { page, reducedMotionFor } from './lib/motion';
import { SNAPSHOT_EVENT, WATCHED_EVENT, onBackendEvent } from './lib/events';
import { useLetGo } from './lib/letGo';
import { useMetricsStore } from './stores/metricsStore';
import { useSettingsStore } from './stores/settingsStore';
import { useUiStore } from './stores/uiStore';
import type { SystemSnapshot } from './types/metrics';
import type { ReadyInfo, ViewId } from './types/models';
import { STORE } from './lib/edition';
import { ErrorBoundary } from './components/feedback/ErrorBoundary';

const BOOT_ATTEMPTS = 8;
const BOOT_CALL_TIMEOUT_MS = 6000;

/** Rejects when `promise` takes longer than `ms`. */
function withTimeout<T>(promise: Promise<T>, ms: number): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const timer = window.setTimeout(() => reject(new Error('The app did not respond in time.')), ms);
    promise.then(
      (value) => {
        window.clearTimeout(timer);
        resolve(value);
      },
      (error: unknown) => {
        window.clearTimeout(timer);
        reject(error instanceof Error ? error : new Error(String(error)));
      },
    );
  });
}

export function App() {
  const [ready, setReady] = useState<ReadyInfo | null>(null);
  const [minBootDone, setMinBootDone] = useState(false);
  const [bootError, setBootError] = useState<string | null>(null);
  const [bootAttempt, setBootAttempt] = useState(0);
  const searchOpen = useUiStore((s) => s.searchOpen);
  const setSearchOpen = useUiStore((s) => s.setSearchOpen);
  const mainRef = useRef<HTMLElement>(null);
  const view = useUiStore((s) => s.view);
  const settings = useSettingsStore((s) => s.settings);
  const loadSettings = useSettingsStore((s) => s.load);
  const pushSnapshot = useMetricsStore((s) => s.push);
  const setWatched = useMetricsStore((s) => s.setWatched);
  const goBack = useUiStore((s) => s.goBack);
  const goForward = useUiStore((s) => s.goForward);

  useJobEvents();
  useLetGo();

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

  // Boot: retry with backoff instead of waiting forever. Early in sign-in
  // (or while a UAC prompt is up) the first calls can fail or stall.
  useEffect(() => {
    let cancelled = false;
    const timer = window.setTimeout(() => setMinBootDone(true), 350);
    const boot = async () => {
      let lastError: unknown = null;
      for (let attempt = 0; attempt < BOOT_ATTEMPTS && !cancelled; attempt += 1) {
        try {
          const info = await withTimeout(invoke<ReadyInfo>('app_ready'), BOOT_CALL_TIMEOUT_MS);
          await withTimeout(loadSettings(), BOOT_CALL_TIMEOUT_MS);
          if (!cancelled) setReady(info);
          return;
        } catch (error) {
          lastError = error;
          await new Promise((resolve) => window.setTimeout(resolve, Math.min(250 * 2 ** attempt, 3000)));
        }
      }
      if (!cancelled) setBootError(messageOf(lastError));
    };
    setBootError(null);
    void boot();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [loadSettings, bootAttempt]);

  // Ctrl+K opens the global search from anywhere.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.ctrlKey && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        setSearchOpen(!useUiStore.getState().searchOpen);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [setSearchOpen]);

  // Live metrics arrive as backend events; keep the ring buffers updated.
  useEffect(() => {
    const unlisten: (() => void)[] = [];
    let cancelled = false;
    const keep = (fn: () => void) => (cancelled ? fn() : unlisten.push(fn));
    void onBackendEvent<SystemSnapshot>(SNAPSHOT_EVENT, pushSnapshot).then(keep);
    void onBackendEvent<boolean>(WATCHED_EVENT, setWatched).then(keep);
    // What was measured before this page opened, so that no chart starts empty.
    void invoke<SystemSnapshot[]>('metrics_recent').then(useMetricsStore.getState().begin).catch(() => {});
    return () => {
      cancelled = true;
      unlisten.forEach((fn) => fn());
    };
  }, [pushSnapshot, setWatched]);

  // Unsaved appearance changes preview live (see usePreviewSettings).
  const previewSettings = usePreviewSettings(settings);
  const resolvedMode = useAppearance(previewSettings);

  if (!ready || !settings || !minBootDone) {
    return <BootLoader error={bootError} onRetry={() => setBootAttempt((attempt) => attempt + 1)} />;
  }

  const route = routeFor(view);
  const Page = route.page;

  return (
    <MotionConfig reducedMotion={reducedMotionFor(previewSettings?.motionLevel ?? settings.motionLevel)}>
      <div className="relative flex h-full flex-col">
        <WallpaperLayer kind={previewSettings?.backdrop ?? 'mica'} />
        <div className="app-backdrop" aria-hidden />
        <TitleBar onOpenSearch={() => setSearchOpen(true)} resolvedMode={resolvedMode} />
        <div className="relative z-10 flex min-h-0 flex-1">
          <Sidebar />
          <main ref={mainRef} className="min-w-0 flex-1 overflow-auto pb-8 pl-4 pr-7 pt-3">
            {/* Pages share this scroller: each one starts at its top, once the old one is gone. */}
            <AnimatePresence
              mode="wait"
              initial={false}
              onExitComplete={() => {
                if (mainRef.current) mainRef.current.scrollTop = 0;
              }}
            >
              <motion.div key={view} variants={page} initial="initial" animate="enter" exit="exit" className="flex flex-col gap-4">
                {usingMockBridge && (
                  <p role="note" className="self-start rounded-full px-3 py-1 text-[11.5px] font-medium text-muted" style={{ background: 'var(--surface-sunken)', border: '1px dashed var(--border-strong)' }}>
                    Browser preview: it can't see this PC. Use the desktop app for real data.
                  </p>
                )}
                <header className="mb-1 flex flex-col gap-1.5">
                  <p className="label-caps">{GROUP_LABEL[route.group]}</p>
                  <h1 className="display-title">
                    {route.lead} <span className="sub">{route.sub}</span>
                  </h1>
                </header>
                {usingMockBridge && !sampleDriverData && route.mode === 'drivers' ? (
                  <DriverPreviewNotice />
                ) : (
                  <ErrorBoundary what={route.label}>
                    <MovedHere view={view} />
                    <Suspense fallback={<PageFallback />}>{Page ? <Page /> : <ComingSoon route={route} />}</Suspense>
                  </ErrorBoundary>
                )}
              </motion.div>
            </AnimatePresence>
          </main>
        </div>
        <CommandPalette open={searchOpen} onClose={() => setSearchOpen(false)} />
        <Toaster />
        <ChangeReview />
        {!STORE && <UpdatePrompt />}
        {!STORE && <WhatsNew version={ready.version} />}
        <WidgetsAreOn />
      </div>
    </MotionConfig>
  );
}
