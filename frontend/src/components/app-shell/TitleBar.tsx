import { ArrowLeft, ArrowRight, Minus, Moon, Search, ShieldAlert, ShieldCheck, Square, Sun, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { insideTauri, invoke } from '../../lib/bridge';
import { restartAsAdmin } from '../../lib/elevation';
import { saveSettings, useSettingsStore } from '../../stores/settingsStore';
import { useUiStore } from '../../stores/uiStore';
import { NotificationCenter } from '../notifications/NotificationCenter';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { Tooltip } from '../ui/Tooltip';
import { SHORT_NAME, STORE } from '../../lib/edition';

/** The neon glass app icon (frontend/public/app-icon.png). */
export function BrandMark({ size = 18 }: { size?: number }) {
  return <img src="/app-icon.png" alt="" width={size} height={size} className="shrink-0 select-none" draggable={false} aria-hidden />;
}

/** Restore icon (two overlapping squares), matching Windows 11 captions. */
function RestoreIcon() {
  return (
    <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1" aria-hidden>
      <rect x="0.5" y="2.5" width="7" height="7" rx="1" />
      <path d="M2.5 2.5V1.5a1 1 0 0 1 1-1h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-1" />
    </svg>
  );
}

function useMaximized(): boolean {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    if (!insideTauri) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void import('@tauri-apps/api/window').then(async ({ getCurrentWindow }) => {
      const win = getCurrentWindow();
      const sync = () => void win.isMaximized().then((value) => !cancelled && setMaximized(value));
      sync();
      const stop = await win.onResized(sync);
      if (cancelled) stop();
      else unlisten = stop;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);
  return maximized;
}

async function windowAction(action: 'minimize' | 'toggleMaximize' | 'close') {
  if (!insideTauri) return;
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  await getCurrentWindow()[action]();
}

/**
 * Frameless window chrome. The whole bar is a drag region (double-click
 * maximizes); interactive controls opt out automatically by not carrying
 * the attribute. Caption buttons mirror Windows 11 sizing and colors.
 */
export function TitleBar({ onOpenSearch, resolvedMode }: { onOpenSearch: () => void; resolvedMode: 'light' | 'dark' }) {
  const maximized = useMaximized();
  const settings = useSettingsStore((s) => s.settings);
  const [elevated, setElevated] = useState<boolean | null>(null);
  const [confirmElevate, setConfirmElevate] = useState(false);
  const canBack = useUiStore((s) => s.back.length > 0);
  const canForward = useUiStore((s) => s.forward.length > 0);
  const goBack = useUiStore((s) => s.goBack);
  const goForward = useUiStore((s) => s.goForward);

  useEffect(() => {
    invoke<boolean>('app_is_elevated')
      .then(setElevated)
      .catch(() => setElevated(false));
  }, []);

  const nextMode = resolvedMode === 'dark' ? 'light' : 'dark';

  return (
    <header data-tauri-drag-region className="relative z-30 flex h-11 shrink-0 items-center gap-3 pl-4">
      <div data-tauri-drag-region className="flex min-w-0 items-center gap-2.5">
        <BrandMark size={20} />
        <span data-tauri-drag-region className="truncate text-[12.5px] font-semibold tracking-tight text-text">
          {SHORT_NAME}
        </span>
        <div className="ml-2 flex items-center">
          <button type="button" className="icon-btn h-7 w-7 disabled:opacity-30" aria-label="Back (Alt+Left)" disabled={!canBack} onClick={goBack}>
            <ArrowLeft size={15} aria-hidden />
          </button>
          <button type="button" className="icon-btn h-7 w-7 disabled:opacity-30" aria-label="Forward (Alt+Right)" disabled={!canForward} onClick={goForward}>
            <ArrowRight size={15} aria-hidden />
          </button>
        </div>
      </div>

      <div data-tauri-drag-region className="flex flex-1 justify-center">
        <button
          type="button"
          onClick={onOpenSearch}
          aria-label="Search everything"
          aria-keyshortcuts="Control+K"
          className="glass-pill flex h-7 w-full max-w-[380px] items-center gap-2 px-3 text-[12px] text-faint transition-colors hover:text-muted"
        >
          <Search size={13} aria-hidden />
          <span className="flex-1 text-left">{STORE ? 'Search pages, widgets and settings…' : 'Search pages, drivers, widgets and settings…'}</span>
          <kbd className="rounded-md px-1.5 text-[10px] font-medium" style={{ background: 'var(--hover)' }}>
            Ctrl K
          </kbd>
        </button>
      </div>

      <div className="flex items-center gap-1">
        {!STORE && elevated !== null && (
          <Tooltip content={elevated ? 'Running as administrator' : 'Some tools need administrator rights'} side="bottom">
            <button
              type="button"
              onClick={() => !elevated && setConfirmElevate(true)}
              className="flex h-7 items-center gap-1.5 rounded-full px-2.5 text-[11.5px] font-medium transition-colors hover:bg-[var(--hover)]"
              style={{ color: elevated ? 'var(--good)' : 'var(--muted)' }}
              aria-label={elevated ? 'Administrator' : 'Standard user. Restart as administrator'}
            >
              {elevated ? <ShieldCheck size={14} aria-hidden /> : <ShieldAlert size={14} aria-hidden />}
              {elevated ? 'Admin' : 'Standard'}
            </button>
          </Tooltip>
        )}
        <NotificationCenter />
        <Tooltip content={nextMode === 'dark' ? 'Switch to dark mode' : 'Switch to light mode'} side="bottom">
          <button
            type="button"
            className="icon-btn h-7 w-7"
            aria-label={nextMode === 'dark' ? 'Switch to dark mode' : 'Switch to light mode'}
            onClick={() => void saveSettings({ mode: nextMode })}
          >
            {resolvedMode === 'dark' ? <Sun size={15} aria-hidden /> : <Moon size={15} aria-hidden />}
          </button>
        </Tooltip>
      </div>

      <div className="flex h-full items-stretch">
        <button type="button" className="caption-btn" aria-label="Minimize" onClick={() => void windowAction('minimize')}>
          <Minus size={14} strokeWidth={1.5} aria-hidden />
        </button>
        <button
          type="button"
          className="caption-btn"
          aria-label={maximized ? 'Restore' : 'Maximize'}
          onClick={() => void windowAction('toggleMaximize')}
        >
          {maximized ? <RestoreIcon /> : <Square size={10} strokeWidth={1.5} aria-hidden />}
        </button>
        <button
          type="button"
          className="caption-btn close"
          aria-label={settings?.closeToTray ? 'Close to tray' : 'Close'}
          title={settings?.closeToTray ? 'Close to tray (keeps running next to the clock)' : 'Close'}
          onClick={() => void windowAction('close')}
        >
          <X size={15} strokeWidth={1.5} aria-hidden />
        </button>
      </div>

      <ConfirmDialog
        open={confirmElevate}
        title="Restart as administrator?"
        body="The utility will close and reopen with administrator rights so tools that change the whole PC (Windows temp, services, some tweaks) can run. Windows will ask for permission."
        confirmLabel="Restart as administrator"
        onCancel={() => setConfirmElevate(false)}
        onConfirm={() => {
          setConfirmElevate(false);
          restartAsAdmin();
        }}
      />
    </header>
  );
}
