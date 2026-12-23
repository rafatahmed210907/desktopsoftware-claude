import { Activity, Keyboard, PanelLeftOpen } from 'lucide-react';
import { useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { useMetricsStore } from '../../stores/metricsStore';
import { OverlayControls } from '../../overlay/OverlayControls';
import { OverlayPreview } from '../../overlay/OverlayPreview';
import { prettyHotkey } from '../../overlay/keys';
import { useOverlaySettings } from '../../overlay/useOverlaySettings';
import { AdminBanner } from '../drivers/AdminBanner';
import { Button } from '../ui/Button';
import { Skeleton } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { Switch } from '../ui/Switch';

/** Overlay settings inside the app: the same controls as the Alt+W panel. */
export function OverlayPage() {
  const { settings, update } = useOverlaySettings();
  const snapshot = useMetricsStore((s) => s.latest);
  const [hotkeys, setHotkeys] = useState<string[]>([]);
  const [elevated, setElevated] = useState(true);

  useEffect(() => {
    invoke<string[]>('overlay_hotkeys').then(setHotkeys).catch(() => {});
    invoke<boolean>('app_is_elevated').then((value) => setElevated(value === true)).catch(() => {});
  }, []);

  if (!settings) {
    return (
      <GlassCard>
        <Skeleton className="h-40 w-full" />
      </GlassCard>
    );
  }

  // Without admin rights the frame rate can still come from RivaTuner.
  const fpsBlocked = !elevated && settings.enabled && settings.metrics.includes('fps') && snapshot?.frameRate?.state === 'unavailable';

  return (
    <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
      {fpsBlocked && (
        <div className="xl:col-span-12">
          <AdminBanner what="Windows only lets administrators count a game’s frames, so FPS shows N/A." rest="Everything else in the overlay works without them." />
        </div>
      )}
      <GlassCard className="xl:col-span-12">
        <div className="flex flex-wrap items-center gap-4">
          <span className="grid h-11 w-11 place-items-center rounded-[14px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.14)' }}>
            <Activity size={20} aria-hidden />
          </span>
          <div className="min-w-0 flex-1">
            <h2 className="font-display text-[18px] font-semibold tracking-tight text-text">{settings.enabled ? 'The overlay is on' : 'The overlay is off'}</h2>
            <p className="text-[12.5px] text-muted">
              Live GPU, CPU, memory and network numbers on top of games and apps. Press{' '}
              <kbd className="rounded border border-[var(--border)] px-1 font-mono text-[11px]">{prettyHotkey(settings.hotkey)}</kbd> anywhere for its controls.
            </p>
          </div>
          <Button variant="secondary" icon={PanelLeftOpen} onClick={() => void invoke('overlay_panel_toggle')}>
            Open controls
          </Button>
          <Switch label="Show the overlay" checked={settings.enabled} onChange={() => void update({ enabled: !settings.enabled })} />
        </div>
      </GlassCard>

      <div className="grid grid-cols-1 items-start gap-4 xl:col-span-12 xl:grid-cols-12">
        <GlassCard title="Preview" subtitle="Exactly where and how it shows on your screen." className="xl:col-span-5">
          <OverlayPreview settings={settings} snapshot={snapshot} />
        </GlassCard>
        <div className="xl:col-span-7">
          <OverlayControls bento settings={settings} update={update} snapshot={snapshot} hotkeys={hotkeys} sections={['layout', 'position', 'style', 'shortcut']} columns="md:grid-cols-2" />
        </div>
      </div>
      <div className="xl:col-span-12">
        <OverlayControls bento settings={settings} update={update} snapshot={snapshot} hotkeys={hotkeys} sections={['metrics']} />
        <p className="flex items-start gap-2 px-1 text-[11.5px] text-muted">
          <Keyboard size={13} className="mt-0.5 shrink-0" aria-hidden />
          The overlay shows over windowed and borderless games. Exclusive fullscreen games draw over everything, including it.
        </p>
      </div>
    </div>
  );
}
