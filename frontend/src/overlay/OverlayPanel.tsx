import { Activity, Keyboard, X } from 'lucide-react';
import { motion, useReducedMotion } from 'motion/react';
import { useEffect, useState } from 'react';
import { invoke } from '../lib/bridge';
import { onBackendEvent } from '../lib/events';
import { useKeyboardSettings } from '../keyboard/useKeyboardSettings';
import { prettyHotkey } from './keys';
import { cn } from '../lib/cn';
import type { AppSettings } from '../types/models';
import { KeyboardTab } from './KeyboardTab';
import { OverlayControls, type ControlSection } from './OverlayControls';
import { OverlayPreview } from './OverlayPreview';
import { SwitchCard } from './SwitchCard';
import { useLiveSnapshot } from './useLiveSnapshot';
import { useOverlaySettings } from './useOverlaySettings';

const TABS: { id: string; label: string; sections: ControlSection[] }[] = [
  { id: 'all', label: 'All', sections: ['monitors', 'metrics', 'layout', 'position', 'style', 'shortcut'] },
  { id: 'stats', label: 'Statistics', sections: ['metrics'] },
  { id: 'layout', label: 'Layout', sections: ['layout', 'position', 'monitors'] },
  { id: 'style', label: 'Style', sections: ['style', 'shortcut'] },
];

/** What the panel is for: each has its own switch and its own options. */
const AREAS = [
  { id: 'performance', label: 'Performance', icon: Activity },
  { id: 'keyboard', label: 'Keyboard & mouse', icon: Keyboard },
] as const;

const PANEL_CLOSE_EVENT = 'overlay://panel-close';
const closeWindow = () => void invoke('overlay_panel_close').catch(() => {});

/**
 * The control panel window (Alt+W): flush against the left edge, 30% of the
 * screen wide, over games too. Always dark glass, in the user's accent.
 * It slides and fades in from the left, and back out to the left when the
 * shortcut, Esc or the close button dismisses it (the window closes when
 * that animation ends). Motion "Off" and Windows' reduce-motion skip it.
 */
export function OverlayPanel() {
  const { settings, update, error } = useOverlaySettings();
  const snapshot = useLiveSnapshot();
  const keyboard = useKeyboardSettings();
  const [hotkeys, setHotkeys] = useState<string[]>([]);
  const [tab, setTab] = useState('all');
  const [area, setArea] = useState<(typeof AREAS)[number]['id']>('performance');
  const [closing, setClosing] = useState(false);
  const [motionLevel, setMotionLevel] = useState<AppSettings['motionLevel']>('full');
  const osReduce = useReducedMotion();
  const still = motionLevel === 'off' || osReduce === true;
  const close = () => setClosing(true);

  useEffect(() => {
    if (closing && still) closeWindow();
  }, [closing, still]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void onBackendEvent<null>(PANEL_CLOSE_EVENT, () => setClosing(true)).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    const root = document.documentElement;
    root.dataset.mode = 'dark';
    root.dataset.glass = 'normal';
    invoke<AppSettings>('get_settings')
      .then((app) => {
        root.dataset.theme = app.theme;
        root.dataset.motion = app.motionLevel;
        setMotionLevel(app.motionLevel);
      })
      .catch(() => {});
    invoke<string[]>('overlay_hotkeys').then(setHotkeys).catch(() => {});
    const onKey = (event: KeyboardEvent) => event.key === 'Escape' && setClosing(true);
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  if (!settings) return null;
  const sections = TABS.find((item) => item.id === tab)?.sections ?? TABS[0]!.sections;

  return (
    <div className="h-screen overflow-hidden">
      <motion.div
        className="overlay-panel flex h-full flex-col overflow-hidden rounded-r-[22px] border-r border-[var(--glass-border)]"
        initial={still ? false : { x: '-100%', opacity: 0 }}
        animate={closing && !still ? { x: '-100%', opacity: 0 } : { x: 0, opacity: 1 }}
        transition={{ duration: closing ? 0.22 : 0.32, ease: closing ? [0.4, 0, 1, 1] : [0.16, 1, 0.3, 1] }}
        onAnimationComplete={() => {
          if (closing) closeWindow();
        }}
      >
        <header className="flex items-center gap-3 px-5 pb-3 pt-5">
          <span className="grid h-10 w-10 place-items-center rounded-[13px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.16)' }}>
            <Activity size={19} aria-hidden />
          </span>
          <div className="min-w-0 flex-1">
            <h1 className="font-display text-[18px] font-semibold tracking-tight text-text">{area === 'keyboard' ? 'Keyboard and mouse' : 'Performance overlay'}</h1>
            <p className="text-[11.5px] text-muted">
              <kbd className="rounded border border-[var(--border)] px-1 font-mono text-[10.5px]">{prettyHotkey(settings.hotkey)}</kbd> or Esc to close
            </p>
          </div>
          <button type="button" onClick={close} aria-label="Close overlay controls" className="icon-btn">
            <X size={17} aria-hidden />
          </button>
        </header>

        <div className="mx-5 mb-3 grid grid-cols-2 gap-1 rounded-[14px] border border-[var(--border)] p-1" role="tablist" aria-label="Overlays">
          {AREAS.map(({ id, label, icon: Icon }) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={area === id}
              onClick={() => setArea(id)}
              className={cn('flex items-center justify-center gap-2 rounded-[10px] py-1.5 text-[12.5px] font-semibold transition-colors', area === id ? 'bg-[rgb(var(--accent-rgb)/0.16)] text-accent' : 'text-muted hover:text-text')}
            >
              <Icon size={15} aria-hidden />
              {label}
            </button>
          ))}
        </div>

        {area === 'keyboard' ? <KeyboardTab keyboard={keyboard} /> : (
        <>
        <SwitchCard
          on={settings.enabled}
          title={settings.enabled ? 'Overlay is on' : 'Overlay is off'}
          hint={`${settings.metrics.length} statistics · ${settings.layout}`}
          label="Show the overlay"
          onChange={() => void update({ enabled: !settings.enabled })}
        />

        {error && (
          <p className="callout callout-bad mx-5 mt-3 text-[12px] text-text" role="alert">
            {error}
          </p>
        )}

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
          <OverlayControls settings={settings} update={update} snapshot={snapshot} hotkeys={hotkeys} sections={sections} />
        </div>
        </>
        )}
      </motion.div>
    </div>
  );
}
