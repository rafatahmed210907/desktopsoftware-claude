import { Activity, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { invoke } from '../lib/bridge';
import { cn } from '../lib/cn';
import type { AppSettings } from '../types/models';
import { Switch } from '../components/ui/Switch';
import { OverlayControls, type ControlSection } from './OverlayControls';
import { OverlayPreview } from './OverlayPreview';
import { useLiveSnapshot } from './useLiveSnapshot';
import { useOverlaySettings } from './useOverlaySettings';

const TABS: { id: string; label: string; sections: ControlSection[] }[] = [
  { id: 'all', label: 'All', sections: ['metrics', 'layout', 'position', 'style', 'shortcut'] },
  { id: 'stats', label: 'Statistics', sections: ['metrics'] },
  { id: 'layout', label: 'Layout', sections: ['layout', 'position'] },
  { id: 'style', label: 'Style', sections: ['style', 'shortcut'] },
];

const close = () => void invoke('overlay_panel_toggle').catch(() => {});

/**
 * The control panel window (Alt+W): the left 30% of the screen, over games
 * too. Always dark glass, in the user's accent. Esc or the shortcut closes it.
 */
export function OverlayPanel() {
  const { settings, update } = useOverlaySettings();
  const snapshot = useLiveSnapshot();
  const [hotkeys, setHotkeys] = useState<string[]>([]);
  const [tab, setTab] = useState('all');

  useEffect(() => {
    const root = document.documentElement;
    root.dataset.mode = 'dark';
    root.dataset.glass = 'normal';
    invoke<AppSettings>('get_settings')
      .then((app) => {
        root.dataset.theme = app.theme;
        root.dataset.motion = app.motionLevel;
      })
      .catch(() => {});
    invoke<string[]>('overlay_hotkeys').then(setHotkeys).catch(() => {});
    const onKey = (event: KeyboardEvent) => event.key === 'Escape' && close();
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  if (!settings) return null;
  const sections = TABS.find((item) => item.id === tab)?.sections ?? TABS[0]!.sections;

  return (
    <div className="h-screen p-3">
      <div className="overlay-panel flex h-full flex-col overflow-hidden rounded-[22px] border border-[var(--glass-border)]">
        <header className="flex items-center gap-3 px-5 pb-3 pt-5">
          <span className="grid h-10 w-10 place-items-center rounded-[13px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.16)' }}>
            <Activity size={19} aria-hidden />
          </span>
          <div className="min-w-0 flex-1">
            <h1 className="font-display text-[18px] font-semibold tracking-tight text-text">Performance overlay</h1>
            <p className="text-[11.5px] text-muted">
              <kbd className="rounded border border-[var(--border)] px-1 font-mono text-[10.5px]">{settings.hotkey}</kbd> or Esc to close
            </p>
          </div>
          <button type="button" onClick={close} aria-label="Close overlay controls" className="icon-btn">
            <X size={17} aria-hidden />
          </button>
        </header>

        <div className="mx-5 flex items-center justify-between gap-3 rounded-[16px] border px-4 py-3" style={{ borderColor: settings.enabled ? 'rgb(var(--accent-rgb) / 0.6)' : 'var(--border)', background: settings.enabled ? 'rgb(var(--accent-rgb) / 0.12)' : 'var(--surface-sunken)' }}>
          <div>
            <p className="text-[14px] font-semibold text-text">{settings.enabled ? 'Overlay is on' : 'Overlay is off'}</p>
            <p className="text-[11.5px] text-muted">{settings.metrics.length} statistics · {settings.layout}</p>
          </div>
          <Switch label="Show the overlay" checked={settings.enabled} onChange={() => update({ enabled: !settings.enabled })} />
        </div>

        <div className="mx-5 mt-3 flex flex-wrap gap-1.5" role="tablist" aria-label="Overlay options">
          {TABS.map((item) => (
            <button
              key={item.id}
              type="button"
              role="tab"
              aria-selected={tab === item.id}
              onClick={() => setTab(item.id)}
              className={cn('rounded-full px-3 py-1 text-[12px] font-medium transition-colors', tab === item.id ? 'bg-[rgb(var(--accent-rgb)/0.16)] text-accent' : 'text-muted hover:text-text')}
            >
              {item.label}
            </button>
          ))}
        </div>

        <div className="mt-3 flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-5 pb-5 [&>*]:shrink-0">
          {/* shrink-0: the preview clips its content, so the scrolling column could squash it to nothing. */}
          <div className="shrink-0">
            <OverlayPreview settings={settings} snapshot={snapshot} />
          </div>
          <OverlayControls settings={settings} update={(patch) => void update(patch)} snapshot={snapshot} hotkeys={hotkeys} sections={sections} />
        </div>
      </div>
    </div>
  );
}
