import { AnimatePresence, MotionConfig, motion } from 'motion/react';
import { Suspense, useEffect, useState } from 'react';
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
import { LiquidFilter } from './components/ui/LiquidFilter';
import { WallpaperLayer } from './components/app-shell/WallpaperLayer';
import { UpdatePrompt } from './components/updater/UpdatePrompt';
import { WhatsNew } from './components/updater/WhatsNew';
import { useJobEvents } from './lib/useJobEvents';
import { useAppearance, usePreviewSettings } from './lib/appearance';
import { invoke, sampleDriverData, usingMockBridge } from './lib/bridge';
import { page, reducedMotionFor } from './lib/motion';
import { SNAPSHOT_EVENT, onBackendEvent } from './lib/events';
import { useMetricsStore } from './stores/metricsStore';
import { useSettingsStore } from './stores/settingsStore';
import { useUiStore } from './stores/uiStore';
import type { SystemSnapshot } from './types/metrics';
import type { ReadyInfo, ViewId } from './types/models';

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
      if (!cancelled) setBootError(lastError instanceof Error ? lastError.message : String(lastError));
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
        <WallpaperLayer active={previewSettings?.backdrop === 'acrylic' || previewSettings?.backdrop === 'glass'} />
        <div className="app-backdrop" aria-hidden />
        <LiquidFilter />
        <TitleBar onOpenSearch={() => setSearchOpen(true)} resolvedMode={resolvedMode} />
        <div className="relative z-10 flex min-h-0 flex-1">
          <Sidebar />
          <main className="min-w-0 flex-1 overflow-auto pb-8 pl-4 pr-7 pt-3">
            <AnimatePresence mode="wait" initial={false}>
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
                  <Suspense fallback={<PageFallback />}>{Page ? <Page /> : <ComingSoon route={route} />}</Suspense>
                )}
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
