import { within } from '../../lang/say';
import { Eye, RotateCcw, Save, ShieldCheck } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import type { BackdropKind, ColorMode, GlassIntensity, MotionLevel, ReadyInfo, ThemeName } from '../../types/models';
import { saveSettings, useSettingsStore } from '../../stores/settingsStore';
import { useChanges } from '../../stores/changesStore';
import { invoke } from '../../lib/bridge';
import { restartAsAdmin } from '../../lib/elevation';
import { cn } from '../../lib/cn';
import { APPEARANCE_LABELS } from '../../lib/appearance';
// The bump script keeps package.json in step with the Rust and Tauri version.
import { version as appVersion } from '../../../package.json';
import { Button } from '../ui/Button';
import { Switch } from '../common/Switch';
import { SegmentedControl } from '../ui/SegmentedControl';
import { useHighlights } from '../../stores/highlights';
import { NewSpot } from '../ui/NewMark';
import { Credits } from './Credits';
import { LanguageSelect } from './LanguageRow';
import { TransferRows } from './TransferRows';
import { WidgetsStartSwitch } from './WidgetsStartRow';
import { APP_NAME, STORE } from '../../lib/edition';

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
        Previewing {pending.map((change) => within(change.label)).join(', ')}. Save to keep, or it goes back when you leave Settings.
      </p>
      <Button size="sm" variant="ghost" icon={RotateCcw} onClick={() => pending.forEach((change) => discard(change.id))}>
        Revert
      </Button>
      <Button size="sm" variant="primary" icon={Save} onClick={() => void save(...pending.map((change) => change.id))}>
        Save
      </Button>
    </div>
  );
}

/** The uninstaller is a program of its own and asks before it does anything. */
function UninstallRow() {
  const [error, setError] = useState<string | null>(null);
  const open = () => {
    setError(null);
    invoke('uninstaller_open').catch((reason: unknown) => setError(String(reason)));
  };
  return (
    <Row title="Remove the app" description={error ?? 'Opens Utility Uninstaller. It asks first, and your settings stay unless you say otherwise'}>
      <Button variant="secondary" size="sm" onClick={open}>
        Uninstall…
      </Button>
    </Row>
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
    <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 rounded-lg px-2 py-2 transition-colors hover:bg-surface-2">
      <div className="min-w-[200px] flex-1">
        <p className="text-[13.5px]">{title}</p>
        {description && <p className="text-[12px] text-faint">{description}</p>}
      </div>
      <div className="flex max-w-full items-center gap-2">{children}</div>
    </div>
  );
}

/** After an update: which buttons and options are new. */
function HighlightRow() {
  const { on, setOn, again } = useHighlights();
  return (
    <NewSpot id="highlightNew">
      <Row title="Highlight new options" description="After an update, sections, pages and options that are new glow until you have seen them">
        <span className="flex items-center gap-2">
          <Button size="sm" variant="ghost" onClick={again}>Show again</Button>
          <Switch checked={on} label="Highlight new options" onChange={() => setOn(!on)} />
        </span>
      </Row>
    </NewSpot>
  );
}

export function SettingsPage() {
  const settings = useSettingsStore((s) => s.settings);
  const update = useSettingsStore((s) => s.update);
  const stage = useChanges((s) => s.stage);
  const changes = useChanges((s) => s.changes);
  const [elevated, setElevated] = useState<boolean | null>(null);
  const [mica, setMica] = useState(true);

  useEffect(() => {
    invoke<ReadyInfo>('app_ready')
      .then((info) => setMica(info.micaAvailable !== false))
      .catch(() => {});
    invoke<boolean>('app_is_elevated')
      .then(setElevated)
      .catch(() => setElevated(false));
  }, []);

  if (!settings) return null;

  const stagedValue = (label: string) => changes.find((change) => change.id === `Settings:${label}`)?.after;
  // The look previews first and is kept with Save; everything else applies at once.
  const option = (label: string, current: string, next: string, apply: () => Promise<void>) => {
    // Picking the saved value again drops the pending change (and its preview).
    if (current === next) {
      if (stagedValue(label) !== undefined) useChanges.getState().discard(`Settings:${label}`);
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

  const theme = (stagedValue('Accent theme') ?? settings.theme) as ThemeName;
  const mode = (stagedValue('Color mode') ?? settings.mode) as ColorMode;
  const glass = (stagedValue('Glass intensity') ?? settings.glassIntensity) as GlassIntensity;
  const motionLevel = (stagedValue('Motion') ?? settings.motionLevel) as MotionLevel;
  const backdrop = (stagedValue('Window backdrop') ?? settings.backdrop) as BackdropKind;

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
        <Row title="Window backdrop" description={`Acrylic and Glass show your desktop blurred behind the window (Glass is clearer).${mica ? " Mica is Windows 11's own material" : ''}`}>
          <SegmentedControl
            label="Window backdrop"
            options={[
              ...(mica ? [{ value: 'mica' as const, label: 'Mica' }] : []),
              { value: 'acrylic', label: 'Acrylic' },
              { value: 'glass', label: 'Glass' },
              { value: 'none', label: 'Gradient' },
            ]}
            // Without Mica the window shows the gradient in its place; the choice stays for the day this PC has Windows 11.
            value={!mica && backdrop === 'mica' ? 'none' : backdrop}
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
          <div className="flex flex-wrap gap-2">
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
      </Section>

      <Section title="Live numbers">
        <Row title="Network unit" description="Bytes or bits per second">
          <SegmentedControl
            label="Network unit"
            options={[
              { value: 'bytes', label: 'Bytes' },
              { value: 'bits', label: 'Bits' },
            ]}
            value={settings.networkUnit}
            onChange={(networkUnit) => void saveSettings({ networkUnit })}
          />
        </Row>
        <Row title="Metrics interval" description="How often the numbers and charts update">
          <SegmentedControl
            label="Metrics interval"
            options={[
              { value: 1000, label: '1 s' },
              { value: 2000, label: '2 s' },
              { value: 5000, label: '5 s' },
            ]}
            value={settings.metricsIntervalMs}
            onChange={(metricsIntervalMs) => void saveSettings({ metricsIntervalMs })}
          />
        </Row>
      </Section>

      <Section title="General">
        <NewSpot id="language">
          <Row title="Language" description="For the whole app and the widgets on your desktop">
            <LanguageSelect />
          </Row>
        </NewSpot>
        <Row title="Start minimized" description="Open quietly instead of showing the window">
          <Switch
            checked={settings.startMinimized}
            label="Start minimized"
            onChange={() => void saveSettings({ startMinimized: !settings.startMinimized })}
          />
        </Row>
        <Row
          title="Close to tray"
          description="On: closing the window keeps the app running in the notification area next to the clock. Off: closing quits the app."
        >
          <Switch
            checked={settings.closeToTray}
            label="Close to tray"
            onChange={() => void saveSettings({ closeToTray: !settings.closeToTray })}
          />
        </Row>
        <Row title="Start with Windows" description="Launch the utility when you sign in">
          <Switch
            checked={settings.startWithWindows}
            label="Start with Windows"
            onChange={() => void saveSettings({ startWithWindows: !settings.startWithWindows })}
          />
        </Row>
        <NewSpot id="widgetsStart">
          <Row title="Start the widgets with Windows" description="If they are on when you shut down or restart, they come back after you sign in">
            <WidgetsStartSwitch />
          </Row>
        </NewSpot>
        <Row title="Desktop notifications" description="Show a Windows notification when a clean or tweak finishes while the app is in the background">
          <Switch
            checked={settings.desktopNotifications}
            label="Desktop notifications"
            onChange={() => void saveSettings({ desktopNotifications: !settings.desktopNotifications })}
          />
        </Row>
        <HighlightRow />
      </Section>

      <Section title="Move to another PC">
        <NewSpot id="transfer">
          <TransferRows row={Row} />
        </NewSpot>
      </Section>

      {!STORE && <Section title="Administrator">
        <Row
          title="Elevation"
          description={
            elevated === null
              ? 'Checking…'
              : elevated
                ? 'Running as administrator: every tool works'
                : 'Standard user: some disk health details and tweaks for the whole PC need administrator rights'
          }
        >
          <span className="status-pill" style={{ color: elevated ? 'var(--good)' : 'var(--warn)' }}>
            {elevated ? 'Administrator' : 'Standard user'}
          </span>
          {!elevated && (
            <button type="button" className="btn-ghost" onClick={restartAsAdmin}>
              <ShieldCheck size={12} aria-hidden /> Restart as administrator
            </button>
          )}
        </Row>
        <Row
          title="Always start as administrator"
          description="Asks for permission when you open the app. With Start with Windows on, it also starts as administrator at sign-in without asking, once the app has run as administrator"
        >
          <Switch
            checked={settings.alwaysStartAsAdmin}
            label="Always start as administrator"
            onChange={() => void saveSettings({ alwaysStartAsAdmin: !settings.alwaysStartAsAdmin })}
          />
        </Row>
      </Section>}

      <Section title="About">
        <Row title="Version" description={APP_NAME}>
          <span className="numeric text-[12.5px] text-muted">v{appVersion}</span>
        </Row>
        {STORE ? (
          <Row title="Remove the app" description="Turn off the widgets and Display colours first, so that your lock screen and your monitors are as they were. Then remove it in Windows under Settings > Apps. Desktop icons you put into folders stay in “Desktop Utility” in your user folder.">
            <span />
          </Row>
        ) : (
          <UninstallRow />
        )}
      </Section>

      <Section title="Credits" hint="The people whose open source work is part of this app.">
        <Credits />
      </Section>
    </div>
  );
}
