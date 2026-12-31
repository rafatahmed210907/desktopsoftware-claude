import { Keyboard } from 'lucide-react';
import { useCallback, useEffect } from 'react';
import { KeyPicker } from '../../keyboard/KeyPicker';
import { KeyboardLive } from '../../keyboard/KeyboardLive';
import { KeyboardPreview } from '../../keyboard/KeyboardPreview';
import { PRESSED } from '../../keyboard/looks';
import { areaOf, pixelsOf, targets, WHOLE } from '../../keyboard/monitors';
import { ScreensPicker } from '../../keyboard/ScreensPicker';
import { Row, SizeAndPlace } from '../../keyboard/SizeAndPlace';
import type { KeyboardMonitor, KeyboardSettings, PressedColor } from '../../keyboard/types';
import { useKeyboardSettings } from '../../keyboard/useKeyboardSettings';
import { usePresses } from '../../keyboard/usePresses';
import { useScreenAnswer } from '../../keyboard/useScreens';
import { IdleSwitch } from '../../overlay/IdleSwitch';
import { VoiceSwitch } from '../../keyboard/VoiceSwitch';
import { invoke } from '../../lib/bridge';
import { cn } from '../../lib/cn';
import { WATCHED_EVENT, onBackendEvent } from '../../lib/events';
import { Skeleton } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { SegmentedControl } from '../ui/SegmentedControl';
import { Slider } from '../ui/Slider';
import { Switch } from '../ui/Switch';

const COLOURS: { value: PressedColor; label: string }[] = [
  { value: 'accent', label: 'Accent' },
  { value: 'white', label: 'White' },
  { value: 'green', label: 'Green' },
  { value: 'cyan', label: 'Cyan' },
  { value: 'yellow', label: 'Yellow' },
];

/** Tells the shell while this page can be seen, so the preview lights up. */
function useWatching() {
  useEffect(() => {
    const watch = (active: boolean) => void invoke('keyboard_watch', { active }).catch(() => {});
    watch(true);
    let unlisten: (() => void) | undefined;
    let disposed = false;
    // Hidden to the tray or minimized: nobody is looking, stop listening.
    void onBackendEvent<boolean>(WATCHED_EVENT, watch).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
      watch(false);
    };
  }, []);
}

/** The keyboard overlay: which keys, where, and how they look. */
export function KeyboardPage() {
  const { settings, letters, update, preview, commit, error } = useKeyboardSettings();
  const store = usePresses('main');
  useWatching();
  // Asked again when the keys are switched, which starts the watching.
  const monitors = useScreenAnswer<KeyboardMonitor[]>('keyboard_monitors', settings?.enabled) ?? [];
  const setKeys = useCallback((keys: number[]) => void update({ keys }), [update]);

  if (!settings) {
    return (
      <GlassCard>
        <Skeleton className="h-40 w-full" />
      </GlassCard>
    );
  }
  const set = (patch: Partial<KeyboardSettings>) => void update(patch);
  // The preview takes the shape of the first monitor that shows the keys.
  const on = targets(settings.monitors, monitors);
  const shownOn = monitors.find((monitor) => on.includes(monitor.key));
  const screen = shownOn ? pixelsOf(shownOn) : { width: window.screen.width || 1920, height: window.screen.height || 1080 };
  const switchRow = (label: string, key: 'mouse' | 'sideButtons' | 'wheel', hint?: string) => (
    <Row label={label} hint={hint}>
      <Switch label={label} checked={settings[key]} disabled={key !== 'mouse' && !settings.mouse} onChange={() => set({ [key]: !settings[key] })} />
    </Row>
  );

  return (
    <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
      {error && (
        <p className="callout callout-bad text-[12.5px] text-text xl:col-span-12" role="alert">
          {error}
        </p>
      )}
      <GlassCard className="xl:col-span-12">
        <div className="flex flex-wrap items-center gap-4">
          <span className="grid h-11 w-11 place-items-center rounded-[14px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.14)' }}>
            <Keyboard size={20} aria-hidden />
          </span>
          <div className="min-w-0 flex-1">
            <h2 className="font-display text-[18px] font-semibold tracking-tight text-text">{settings.enabled ? 'The keys are on the screen' : 'The keys are off'}</h2>
            <p className="text-[12.5px] text-muted">Your keys and mouse on top of games and apps, lighting up as you press them.</p>
          </div>
          <Switch label="Show the keys on the screen" checked={settings.enabled} onChange={() => set({ enabled: !settings.enabled })} />
        </div>
        <p className="callout mt-4 text-[12.5px] text-text">
          Anyone who can see your screen or stream sees the keys you press here. Switch it off before you type a password. Nothing you press is saved or sent anywhere.
        </p>
      </GlassCard>

      <GlassCard title="Your keys" subtitle="Press some to try them." className="xl:col-span-7">
        <KeyboardLive settings={settings} letters={letters} store={store} />
      </GlassCard>
      <GlassCard title="Style" className="xl:col-span-5">
        <div className="flex flex-col gap-3">
          <VoiceSwitch checked={settings.voiceDot} onChange={(voiceDot) => set({ voiceDot })} />
          <IdleSwitch what="keys" checked={settings.hideIdle} onChange={(hideIdle) => set({ hideIdle })} />
          <Row label="Look">
            <SegmentedControl
              label="Look"
              size="sm"
              value={settings.style}
              onChange={(style) => set({ style })}
              options={[
                { value: 'glass', label: 'Glass' },
                { value: 'outline', label: 'Outline' },
              ]}
            />
          </Row>
          <Slider label="Glass" value={settings.opacity} min={0} max={100} onSlide={(opacity) => preview({ opacity })} onCommit={commit} />
          <Row label="Pressed key">
            <div className="flex gap-1.5">
              {COLOURS.map((colour) => (
                <button
                  key={colour.value}
                  type="button"
                  title={colour.label}
                  aria-label={`Pressed key colour ${colour.label}`}
                  aria-pressed={settings.pressedColor === colour.value}
                  onClick={() => set({ pressedColor: colour.value })}
                  className={cn('grid h-7 w-7 place-items-center rounded-full border-2 transition-transform', settings.pressedColor === colour.value ? 'scale-110 border-[var(--accent)]' : 'border-transparent')}
                >
                  <span className="h-4 w-4 rounded-full ring-1 ring-black/20" style={{ background: PRESSED[colour.value].fill }} />
                </button>
              ))}
            </div>
          </Row>
          <Row label="Shift, Tab and so on">
            <SegmentedControl
              label="Shift, Tab and so on"
              size="sm"
              value={settings.legends}
              onChange={(legends) => set({ legends })}
              options={[
                { value: 'symbols', label: 'Symbols' },
                { value: 'names', label: 'Names' },
              ]}
            />
          </Row>
        </div>
      </GlassCard>

      <GlassCard title="Keys" subtitle="Click a key to add or remove it." className="xl:col-span-12">
        <KeyPicker keys={settings.keys} letters={letters} symbols={settings.legends === 'symbols'} onChange={setKeys} />
      </GlassCard>

      <GlassCard title="Where they are" subtitle={`${shownOn ? `Display ${shownOn.number}` : 'Your screen'}. Drag them, or use the arrow keys.`} className="xl:col-span-7">
        <div className="mx-auto w-full max-w-[720px]">
          <KeyboardPreview
            settings={settings}
            letters={letters}
            store={store}
            screen={screen}
            area={shownOn ? areaOf(shownOn) : WHOLE}
            onSlide={preview}
            onCommit={commit}
            onMove={set}
          />
        </div>
      </GlassCard>
      <GlassCard title="Size and position" subtitle="X goes from left to right, Y from top to bottom." className="xl:col-span-5">
        <div className="flex flex-col gap-3">
          <SizeAndPlace settings={settings} update={update} preview={preview} commit={commit} />
        </div>
      </GlassCard>

      <GlassCard title="Monitors" subtitle="Click the ones that show the keys." className="xl:col-span-7">
        <ScreensPicker
          what="keys"
          monitors={monitors}
          chosen={settings.monitors}
          follow={settings.followMouse}
          onChange={(chosen) => set({ monitors: chosen })}
          onFollow={(followMouse) => set({ followMouse })}
        />
      </GlassCard>
      <GlassCard title="Mouse" className="xl:col-span-5">
        <div className="flex flex-col gap-3">
          {switchRow('Show the mouse', 'mouse')}
          {switchRow('Side buttons', 'sideButtons', 'Mouse buttons 4 and 5')}
          {switchRow('Wheel', 'wheel', 'Press, scroll up and down')}
          <Row label="Move them separately" hint="The mouse gets its own place">
            <Switch label="Move them separately" checked={settings.separate} disabled={!settings.mouse} onChange={() => set({ separate: !settings.separate })} />
          </Row>
          {settings.mouse && !settings.separate && (
            <Row label="Mouse stands">
              <SegmentedControl
                label="Mouse stands"
                size="sm"
                value={settings.mouseSide}
                onChange={(mouseSide) => set({ mouseSide })}
                options={[
                  { value: 'left', label: 'Left' },
                  { value: 'right', label: 'Right' },
                ]}
              />
            </Row>
          )}
        </div>
      </GlassCard>

      <p className="px-1 text-[11.5px] text-muted xl:col-span-12">
        Exclusive fullscreen games draw over everything, including this. Windows shows no keys on the lock screen or on administrator (UAC) prompts. Keys typed into programs run as administrator are only seen if this app
        runs as administrator, too.
      </p>
    </div>
  );
}
