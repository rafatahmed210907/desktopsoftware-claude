import type { ThemeName, ViewId } from '../../types/models';
import { useSettingsStore } from '../../stores/settingsStore';
import { cn } from '../../lib/cn';

const THEMES: { id: ThemeName; label: string; swatch: string }[] = [
  { id: 'midnight', label: 'Midnight', swatch: '#7dd3fc' },
  { id: 'cyan', label: 'Cyan', swatch: '#22d3ee' },
  { id: 'violet', label: 'Violet', swatch: '#a78bfa' },
  { id: 'ember', label: 'Ember', swatch: '#fb7185' },
  { id: 'lime', label: 'Lime', swatch: '#a3e635' },
  { id: 'amber', label: 'Amber', swatch: '#fbbf24' },
];

const PLACEHOLDER_PAGES: Partial<Record<ViewId, string>> = {
  disks: 'Disk health details arrive with the storage probe phase.',
  network: 'Network history arrives with the telemetry phase.',
  cleaner: 'Cleaner tools arrive in the cleaner phase.',
  startup: 'Startup manager arrives in the startup phase.',
  debloat: 'Debloat and customization tools arrive in the debloat phase.',
  audit: 'The audit log viewer arrives with the audit phase.',
};

export function PlaceholderPage({ view }: { view: ViewId }) {
  return (
    <div className="panel glass animate-rise-in flex min-h-48 items-center justify-center p-8 text-center text-muted">
      {PLACEHOLDER_PAGES[view] ?? 'Coming soon.'}
    </div>
  );
}

export function SettingsPage() {
  const settings = useSettingsStore((s) => s.settings);
  const update = useSettingsStore((s) => s.update);
  if (!settings) return null;

  return (
    <div className="flex max-w-2xl flex-col gap-6">
      <section className="panel glass p-5">
        <h2 className="text-sm font-semibold">Accent theme</h2>
        <div className="mt-4 flex flex-wrap gap-3">
          {THEMES.map((theme) => (
            <button
              key={theme.id}
              type="button"
              onClick={() => void update({ theme: theme.id })}
              aria-pressed={settings.theme === theme.id}
              className={cn(
                'flex items-center gap-2 rounded-xl border px-3 py-2 text-sm transition-colors',
                settings.theme === theme.id
                  ? 'border-accent text-text'
                  : 'border-border text-muted hover:text-text',
              )}
            >
              <span className="h-3 w-3 rounded-full" style={{ background: theme.swatch }} aria-hidden />
              {theme.label}
            </button>
          ))}
        </div>
      </section>

      <section className="panel glass flex flex-col gap-3 p-5">
        <h2 className="text-sm font-semibold">Preferences</h2>
        <Toggle
          label="Reduce motion"
          checked={settings.reduceMotion}
          onChange={(reduceMotion) => void update({ reduceMotion })}
        />
        <Toggle
          label="Glass blur effects"
          checked={settings.glassBlur}
          onChange={(glassBlur) => void update({ glassBlur })}
        />
        <Toggle
          label="Start with Windows"
          checked={settings.startWithWindows}
          onChange={(startWithWindows) => void update({ startWithWindows })}
        />
      </section>
    </div>
  );
}

function Toggle({ label, checked, onChange }: { label: string; checked: boolean; onChange: (value: boolean) => void }) {
  return (
    <label className="flex items-center justify-between gap-4 text-sm">
      <span>{label}</span>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        onClick={() => onChange(!checked)}
        className={cn(
          'relative h-6 w-11 rounded-full transition-colors duration-150',
          checked ? 'bg-accent' : 'bg-surface-2 border border-border',
        )}
      >
        <span
          className={cn(
            'absolute top-0.5 h-5 w-5 rounded-full bg-white transition-transform duration-150',
            checked ? 'translate-x-[22px]' : 'translate-x-0.5',
          )}
        />
      </button>
    </label>
  );
}
