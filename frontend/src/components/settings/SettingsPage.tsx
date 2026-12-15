import { ShieldCheck } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { ThemeName, ViewId } from '../../types/models';
import { useSettingsStore } from '../../stores/settingsStore';
import { invoke } from '../../lib/bridge';
import { cn } from '../../lib/cn';
import { Switch } from '../common/Switch';

const THEMES: { id: ThemeName; label: string; swatch: string }[] = [
  { id: 'midnight', label: 'Mint', swatch: '#86efab' },
  { id: 'cyan', label: 'Cyan', swatch: '#67e8f9' },
  { id: 'violet', label: 'Violet', swatch: '#c4b5fd' },
  { id: 'ember', label: 'Ember', swatch: '#fda4af' },
  { id: 'lime', label: 'Lime', swatch: '#bef264' },
  { id: 'amber', label: 'Amber', swatch: '#fcd34d' },
];

const PLACEHOLDER_PAGES: Partial<Record<ViewId, string>> = {
  network: 'Network history arrives with the telemetry phase.',
};

export function PlaceholderPage({ view }: { view: ViewId }) {
  return (
    <div className="panel glass animate-rise-in flex min-h-48 items-center justify-center p-8 text-center text-muted">
      {PLACEHOLDER_PAGES[view] ?? 'Coming soon.'}
    </div>
  );
}

function Section({ title, hint, children }: { title: string; hint?: string; children: React.ReactNode }) {
  return (
    <section className="panel glass p-5">
      <h2 className="marker text-[11px] font-medium uppercase tracking-[0.12em] text-muted">{title}</h2>
      {hint && <p className="mb-4 mt-1 text-[10.5px] text-faint">{hint}</p>}
      <div className={cn('flex flex-col gap-1', !hint && 'mt-4')}>{children}</div>
    </section>
  );
}

function Row({ title, description, children }: { title: string; description?: string; children: React.ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-4 rounded-lg px-2 py-2 transition-colors hover:bg-surface-2">
      <div className="min-w-0">
        <p className="text-[12px]">{title}</p>
        {description && <p className="text-[10px] text-faint">{description}</p>}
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
            'rounded-md px-2.5 py-1 text-[11px] transition-colors',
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
  const [elevated, setElevated] = useState<boolean | null>(null);

  useEffect(() => {
    invoke<boolean>('app_is_elevated')
      .then(setElevated)
      .catch(() => setElevated(false));
  }, []);

  if (!settings) return null;

  const restartElevated = () => {
    void invoke('app_restart_elevated').catch(() => {});
  };

  return (
    <div className="flex max-w-3xl flex-col gap-4">
      <Section title="Appearance">
        <Row title="Accent theme" description="Applies to the whole interface">
          <div className="flex flex-wrap justify-end gap-2">
            {THEMES.map((theme) => (
              <button
                key={theme.id}
                type="button"
                onClick={() => void update({ theme: theme.id })}
                aria-pressed={settings.theme === theme.id}
                className={cn(
                  'flex items-center gap-2 rounded-lg border px-2.5 py-1.5 text-[11px] transition-colors',
                  settings.theme === theme.id
                    ? 'border-accent text-text'
                    : 'border-border text-muted hover:text-text',
                )}
              >
                <span
                  className="h-2.5 w-2.5 rounded-full"
                  style={{ background: theme.swatch }}
                  aria-hidden
                />
                {theme.label}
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
            value={settings.networkUnit}
            onChange={(networkUnit) => void update({ networkUnit })}
          />
        </Row>
        <Row title="Metrics interval" description="How often the sampler ticks">
          <Segmented
            options={[
              { value: 1000, label: '1 s' },
              { value: 2000, label: '2 s' },
              { value: 5000, label: '5 s' },
            ]}
            value={settings.metricsIntervalMs}
            onChange={(metricsIntervalMs) => void update({ metricsIntervalMs })}
          />
        </Row>
      </Section>

      <Section title="General">
        <Row title="Reduce motion" description="Disable non-essential animations">
          <Switch
            checked={settings.reduceMotion}
            label="Reduce motion"
            onChange={() => void update({ reduceMotion: !settings.reduceMotion })}
          />
        </Row>
        <Row title="Glass blur" description="Translucent card surfaces">
          <Switch
            checked={settings.glassBlur}
            label="Glass blur"
            onChange={() => void update({ glassBlur: !settings.glassBlur })}
          />
        </Row>
        <Row title="Start minimized" description="Open quietly instead of showing the window">
          <Switch
            checked={settings.startMinimized}
            label="Start minimized"
            onChange={() => void update({ startMinimized: !settings.startMinimized })}
          />
        </Row>
        <Row title="Start with Windows" description="Launch the utility when you sign in">
          <Switch
            checked={settings.startWithWindows}
            label="Start with Windows"
            onChange={() => void update({ startWithWindows: !settings.startWithWindows })}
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
                ? 'Running elevated: SMART health, HKLM tweaks and servicing work'
                : 'Standard user: some disk health and machine-wide tweaks need elevation'
          }
        >
          <span
            className="status-pill"
            style={{ color: elevated ? 'var(--good)' : 'var(--warn)' }}
          >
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
          description="The app relaunches elevated the next time it opens"
        >
          <Switch
            checked={settings.alwaysStartAsAdmin}
            label="Always start as administrator"
            onChange={() => void update({ alwaysStartAsAdmin: !settings.alwaysStartAsAdmin })}
          />
        </Row>
      </Section>

      <Section title="About">
        <Row title="Version" description="Windows All-in-One Utility">
          <span className="numeric text-[11px] text-muted">v1.0.1</span>
        </Row>
        <Row title="Log level" description="Verbosity of the log file">
          <Segmented
            options={[
              { value: 'error', label: 'Error' },
              { value: 'warn', label: 'Warn' },
              { value: 'info', label: 'Info' },
              { value: 'debug', label: 'Debug' },
            ]}
            value={settings.logLevel}
            onChange={(logLevel) => void update({ logLevel })}
          />
        </Row>
      </Section>
    </div>
  );
}
