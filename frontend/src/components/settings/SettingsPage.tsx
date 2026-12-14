import type { ThemeName, ViewId } from '../../types/models';
import { useSettingsStore } from '../../stores/settingsStore';
import { cn } from '../../lib/cn';

const THEMES: { id: ThemeName; label: string; swatch: string }[] = [
  { id: 'midnight', label: 'Mint', swatch: '#86efab' },
  { id: 'cyan', label: 'Cyan', swatch: '#67e8f9' },
  { id: 'violet', label: 'Violet', swatch: '#c4b5fd' },
  { id: 'ember', label: 'Ember', swatch: '#fda4af' },
  { id: 'lime', label: 'Lime', swatch: '#bef264' },
  { id: 'amber', label: 'Amber', swatch: '#fcd34d' },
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
    <div className="flex items-center justify-between gap-4 text-sm">
      <span className="min-w-0 flex-1">{label}</span>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        onClick={() => onChange(!checked)}
        className={cn(
          'relative h-5 w-9 shrink-0 rounded-full p-0.5 transition-colors duration-150',
          checked ? 'bg-accent' : 'border border-border bg-surface-2',
        )}
      >
        <span
          className={cn(
            'block h-4 w-4 rounded-full transition-transform duration-150',
            checked ? 'translate-x-4 bg-[var(--on-accent)]' : 'translate-x-0 bg-white',
          )}
        />
      </button>
    </div>
  );
}
