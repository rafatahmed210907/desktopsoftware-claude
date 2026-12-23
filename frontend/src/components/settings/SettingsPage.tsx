import { Eye, RotateCcw, Save, ShieldCheck } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import type { BackdropKind, ColorMode, GlassIntensity, MotionLevel, ThemeName } from '../../types/models';
import { useSettingsStore } from '../../stores/settingsStore';
import { useChanges } from '../../stores/changesStore';
import { invoke } from '../../lib/bridge';
import { cn } from '../../lib/cn';
import { APPEARANCE_LABELS } from '../../lib/appearance';
// The bump script keeps package.json in step with the Rust and Tauri version.
import { version as appVersion } from '../../../package.json';
import { Button } from '../ui/Button';
import { Switch } from '../common/Switch';
import { SegmentedControl } from '../ui/SegmentedControl';

const THEMES: { id: ThemeName; label: string }[] = [
  { id: 'midnight', label: 'Neon mint' },
  { id: 'blue', label: 'Blue' },
  { id: 'violet', label: 'Violet' },
  { id: 'cyan', label: 'Cyan' },
  { id: 'ember', label: 'Ember' },
  { id: 'lime', label: 'Lime' },
  { id: 'amber', label: 'Amber' },
];

const APPEARANCE_IDS = Object.keys(APPEARANCE_LABELS).map((label) => `Settings:${label}`);

/**
 * Unsaved appearance changes preview live; this bar keeps or drops them.
 * Leaving Settings without saving puts the saved look back.
 */
function AppearancePreviewBar() {
  // Select the stable array, filter outside: a filtered selector result is a
  // new array every time, which re-renders forever.
  const changes = useChanges((s) => s.changes);
  const pending = useMemo(() => changes.filter((change) => APPEARANCE_IDS.includes(change.id)), [changes]);
  const save = useChanges((s) => s.save);
  const discard = useChanges((s) => s.discard);

  // Unsaved previews never outlive the page.
  useEffect(
    () => () => {
      const { changes, discard: drop } = useChanges.getState();
      changes.filter((change) => APPEARANCE_IDS.includes(change.id)).forEach((change) => drop(change.id));
    },
    [],
  );

  if (pending.length === 0) return null;
  return (
    <div className="mb-3 flex flex-wrap items-center gap-3 rounded-[12px] px-3 py-2.5" style={{ background: 'rgb(var(--accent-rgb) / 0.1)' }} role="status">
      <Eye size={15} className="shrink-0 text-accent" aria-hidden />
      <p className="min-w-0 flex-1 text-[12.5px] text-text">
        Previewing {pending.map((change) => change.label.toLowerCase()).join(', ')}. Save to keep, or it goes back when you leave Settings.
      </p>
      <Button size="sm" variant="ghost" icon={RotateCcw} onClick={() => pending.forEach((change) => discard(change.id))}>
        Revert
      </Button>
      <Button size="sm" variant="primary" icon={Save} onClick={() => void Promise.all(pending.map((change) => save(change.id)))}>
        Save
      </Button>
    </div>
  );
}

function Section({ title, hint, children }: { title: string; hint?: string; children: React.ReactNode }) {
  return (
    <section className="panel glass p-5">
      <h2 className="marker text-[12px] font-medium uppercase tracking-[0.12em] text-muted">{title}</h2>
      {hint && <p className="mb-4 mt-1 text-[12px] text-faint">{hint}</p>}
      <div className={cn('flex flex-col gap-1', !hint && 'mt-4')}>{children}</div>
    </section>
  );
}

function Row({ title, description, children }: { title: string; description?: string; children: React.ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-4 rounded-lg px-2 py-2 transition-colors hover:bg-surface-2">
      <div className="min-w-0">
        <p className="text-[13.5px]">{title}</p>
        {description && <p className="text-[12px] text-faint">{description}</p>}
      </div>
      <div className="flex shrink-0 items-center gap-2">{children}</div>
    </div>
  );
}

function Segmented<T extends string | number>({
  options,
  value,
  onChange,
}: {
  options: { value: T; label: string }[];
  value: T | undefined;
  onChange: (value: T) => void;
}) {
  return (
    <div className="flex rounded-lg border border-border p-0.5">
      {options.map((option) => (
        <button
          key={String(option.value)}
          type="button"
          onClick={() => onChange(option.value)}
          aria-pressed={value === option.value}
          className={cn(
            'rounded-md px-2.5 py-1 text-[12.5px] transition-colors',
            value === option.value ? 'bg-[rgb(var(--accent-rgb)/0.14)] text-accent' : 'text-muted hover:text-text',
          )}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

export function SettingsPage() {
  const settings = useSettingsStore((s) => s.settings);
  const update = useSettingsStore((s) => s.update);
  const stage = useChanges((s) => s.stage);
  const stagedValue = useChanges((s) => s.stagedValue);
  const [elevated, setElevated] = useState<boolean | null>(null);

  useEffect(() => {
    invoke<boolean>('app_is_elevated')
      .then(setElevated)
      .catch(() => setElevated(false));
  }, []);

  if (!settings) return null;

  // Settings are staged and shown in the Change review panel before applying.
  const bool = (label: string, current: boolean) => {
    const staged = stagedValue('Settings', label);
    return staged === undefined ? current : staged === 'on';
  };
  const stageBool = (label: string, current: boolean, apply: (next: boolean) => Promise<void>) => {
    stage({
      section: 'Settings',
      label,
      kind: 'modified',
      before: current ? 'on' : 'off',
      after: !current ? 'on' : 'off',
      apply: () => apply(!current),
    });
  };
  const option = (label: string, current: string, next: string, apply: () => Promise<void>) => {
    // Picking the saved value again drops the pending change (and its preview).
    if (current === next) {
      if (stagedValue('Settings', label) !== undefined) useChanges.getState().discard(`Settings:${label}`);
      return;
    }
    stage({
      section: 'Settings',
      label,
      kind: 'modified',
      before: current,
      after: next,
      apply,
    });
  };

  const theme = (stagedValue('Settings', 'Accent theme') ?? settings.theme) as ThemeName;
  const mode = (stagedValue('Settings', 'Color mode') ?? settings.mode) as ColorMode;
  const glass = (stagedValue('Settings', 'Glass intensity') ?? settings.glassIntensity) as GlassIntensity;
  const motionLevel = (stagedValue('Settings', 'Motion') ?? settings.motionLevel) as MotionLevel;
  const backdrop = (stagedValue('Settings', 'Window backdrop') ?? settings.backdrop) as BackdropKind;
  const unit = (stagedValue('Settings', 'Network unit') ?? settings.networkUnit) as 'bytes' | 'bits';
  const interval = Number(
    stagedValue('Settings', 'Metrics interval') ?? settings.metricsIntervalMs,
  ) as 1000 | 2000 | 5000;
  const logLevel = (stagedValue('Settings', 'Log level') ?? settings.logLevel) as
    | 'error'
    | 'warn'
    | 'info'
    | 'debug';

  const restartElevated = () => {
    void invoke('app_restart_elevated').catch(() => {});
  };

  return (
    <div className="flex max-w-3xl flex-col gap-4">
      <Section title="Appearance" hint="Changes preview right away. Save keeps them; leaving Settings without saving puts the old look back.">
        <AppearancePreviewBar />
        <Row title="Color mode" description="Light frosted glass, dark glass, or follow Windows">
          <SegmentedControl
            label="Color mode"
            options={[
              { value: 'light', label: 'Light' },
              { value: 'dark', label: 'Dark' },
              { value: 'system', label: 'System' },
            ]}
            value={mode}
            onChange={(next) => option('Color mode', settings.mode, next, () => update({ mode: next }))}
          />
        </Row>
        <Row title="Window backdrop" description="Acrylic and Glass show your desktop blurred behind the window (Glass is clearer). Mica is Windows 11's own material">
          <SegmentedControl
            label="Window backdrop"
            options={[
              { value: 'mica', label: 'Mica' },
              { value: 'acrylic', label: 'Acrylic' },
              { value: 'glass', label: 'Glass' },
              { value: 'none', label: 'Gradient' },
            ]}
            value={backdrop}
            onChange={(next) => option('Window backdrop', settings.backdrop, next, () => update({ backdrop: next }))}
          />
        </Row>
        <Row title="Glass intensity" description="How translucent cards are. Off is fastest">
          <SegmentedControl
            label="Glass intensity"
            options={[
              { value: 'off', label: 'Off' },
              { value: 'subtle', label: 'Subtle' },
              { value: 'normal', label: 'Normal' },
              { value: 'vivid', label: 'Vivid' },
            ]}
            value={glass}
            onChange={(next) =>
              option('Glass intensity', settings.glassIntensity, next, () => update({ glassIntensity: next }))
            }
          />
        </Row>
        <Row title="Motion" description="Animations across the app. Windows' reduce-motion setting is always honored">
          <SegmentedControl
            label="Motion"
            options={[
              { value: 'full', label: 'Full' },
              { value: 'reduced', label: 'Reduced' },
              { value: 'off', label: 'Off' },
            ]}
            value={motionLevel}
            onChange={(next) => option('Motion', settings.motionLevel, next, () => update({ motionLevel: next }))}
          />
        </Row>
        <Row title="Accent theme" description="Applies to the whole interface">
          <div className="flex flex-wrap justify-end gap-2">
            {THEMES.map((item) => (
              <button
                key={item.id}
                type="button"
                onClick={() => option('Accent theme', settings.theme, item.id, () => update({ theme: item.id }))}
                aria-pressed={theme === item.id}
                className={cn(
                  'flex items-center gap-2 rounded-lg border px-2.5 py-1.5 text-[12.5px] transition-colors',
                  theme === item.id ? 'border-accent text-text' : 'border-border text-muted hover:text-text',
                )}
              >
                <span className="h-2.5 w-2.5 rounded-full" style={{ background: `var(--swatch-${item.id})` }} aria-hidden />
                {item.label}
              </button>
            ))}
          </div>
        </Row>
        <Row title="Network unit" description="Bytes or bits per second">
          <Segmented
            options={[
              { value: 'bytes', label: 'Bytes' },
              { value: 'bits', label: 'Bits' },
            ]}
            value={unit}
            onChange={(next) => option('Network unit', settings.networkUnit, next, () => update({ networkUnit: next }))}
          />
        </Row>
        <Row title="Metrics interval" description="How often the sampler ticks">
          <Segmented
            options={[
              { value: 1000, label: '1 s' },
              { value: 2000, label: '2 s' },
              { value: 5000, label: '5 s' },
            ]}
            value={interval}
            onChange={(next) =>
              option('Metrics interval', String(settings.metricsIntervalMs), String(next), () =>
                update({ metricsIntervalMs: next }),
              )
            }
          />
        </Row>
      </Section>

      <Section title="General">
        <Row title="Start minimized" description="Open quietly instead of showing the window">
          <Switch
            checked={bool('Start minimized', settings.startMinimized)}
            label="Start minimized"
            onChange={() =>
              stageBool('Start minimized', settings.startMinimized, (next) => update({ startMinimized: next }))
            }
          />
        </Row>
        <Row
          title="Close to tray"
          description="On: closing the window keeps the app running in the notification area next to the clock. Off: closing quits the app."
        >
          <Switch
            checked={bool('Close to tray', settings.closeToTray)}
            label="Close to tray"
            onChange={() => stageBool('Close to tray', settings.closeToTray, (next) => update({ closeToTray: next }))}
          />
        </Row>
        <Row title="Start with Windows" description="Launch the utility when you sign in">
          <Switch
            checked={bool('Start with Windows', settings.startWithWindows)}
            label="Start with Windows"
            onChange={() =>
              stageBool('Start with Windows', settings.startWithWindows, (next) => update({ startWithWindows: next }))
            }
          />
        </Row>
        <Row title="Desktop notifications" description="Show a Windows notification when a clean or tweak finishes while the app is in the background">
          <Switch
            checked={bool('Desktop notifications', settings.desktopNotifications)}
            label="Desktop notifications"
            onChange={() =>
              stageBool('Desktop notifications', settings.desktopNotifications, (next) => update({ desktopNotifications: next }))
            }
          />
        </Row>
      </Section>

      <Section title="Administrator">
        <Row
          title="Elevation"
          description={
            elevated === null
              ? 'Checking…'
              : elevated
                ? 'Running elevated: SMART health, machine-wide tweaks and servicing work'
                : 'Standard user: some disk health and machine-wide tweaks need elevation'
          }
        >
          <span className="status-pill" style={{ color: elevated ? 'var(--good)' : 'var(--warn)' }}>
            {elevated ? 'Administrator' : 'Standard user'}
          </span>
          {!elevated && (
            <button type="button" className="btn-ghost" onClick={restartElevated}>
              <ShieldCheck size={12} aria-hidden /> Restart as administrator
            </button>
          )}
        </Row>
        <Row
          title="Always start as administrator"
          description="Asks for permission when you open the app. With Start with Windows on, it also starts as administrator at sign-in without asking, once the app has run as administrator"
        >
          <Switch
            checked={bool('Always start as administrator', settings.alwaysStartAsAdmin)}
            label="Always start as administrator"
            onChange={() =>
              stageBool('Always start as administrator', settings.alwaysStartAsAdmin, (next) =>
                update({ alwaysStartAsAdmin: next }),
              )
            }
          />
        </Row>
      </Section>

      <Section title="About">
        <Row title="Version" description="Windows All-in-One Utility">
          <span className="numeric text-[12.5px] text-muted">v{appVersion}</span>
        </Row>
        <Row title="Log level" description="Verbosity of the log file">
          <Segmented
            options={[
              { value: 'error', label: 'Error' },
              { value: 'warn', label: 'Warn' },
              { value: 'info', label: 'Info' },
              { value: 'debug', label: 'Debug' },
            ]}
            value={logLevel}
            onChange={(next) =>
              option('Log level', settings.logLevel, next, () => update({ logLevel: next }))
            }
          />
        </Row>
      </Section>
    </div>
  );
}
