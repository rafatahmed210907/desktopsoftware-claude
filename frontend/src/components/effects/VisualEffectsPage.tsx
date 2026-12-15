import { useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { Switch } from '../common/Switch';

interface VisualEffect {
  id: string;
  label: string;
  description: string;
  enabled: boolean;
}

interface VisualEffectsState {
  mode: number;
  effects: VisualEffect[];
}

const MODES = [
  { id: 0, label: 'Let Windows choose' },
  { id: 1, label: 'Best appearance' },
  { id: 2, label: 'Best performance' },
  { id: 3, label: 'Custom' },
];

export function VisualEffectsPage() {
  const [state, setState] = useState<VisualEffectsState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<VisualEffectsState>('visual_effects_get')
      .then(setState)
      .catch((err) => setError(String(err)));
  }, []);

  const applyMode = async (mode: number) => {
    setBusy(true);
    try {
      setState(await invoke<VisualEffectsState>('visual_effects_mode', { mode }));
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const flip = async (id: string, enabled: boolean) => {
    try {
      setState(await invoke<VisualEffectsState>('visual_effect_set', { id, enabled }));
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <div className="flex max-w-3xl flex-col gap-4">
      <p className="text-[13px] text-muted">
        The live values from Windows&rsquo; <span className="code-chip">Performance Options</span>.
        The page reads the current system state on open, and every change is applied instantly.
      </p>
      {error && (
        <div role="alert" className="callout callout-bad text-[14px]">
          {error}
        </div>
      )}

      <section className="panel glass p-5" aria-label="Preset">
        <p className="label-caps mb-3">Preset</p>
        <div className="flex flex-wrap gap-2">
          {MODES.map((mode) => (
            <button
              key={mode.id}
              type="button"
              disabled={busy || state === null}
              onClick={() => void applyMode(mode.id)}
              className={`rounded-lg border px-3 py-1.5 text-[13px] transition-colors ${
                state?.mode === mode.id
                  ? 'glow-sm border-accent text-accent'
                  : 'border-border text-muted hover:text-text'
              }`}
            >
              {mode.label}
            </button>
          ))}
        </div>
      </section>

      <section className="panel glass flex flex-col p-2" aria-label="Visual effects">
        {state === null && <p className="p-3 text-[14px] text-muted">Reading system settings…</p>}
        {(state?.effects ?? []).map((effect) => (
          <div
            key={effect.id}
            className="flex items-center justify-between gap-4 rounded-lg px-3 py-2.5 transition-colors hover:bg-surface-2"
          >
            <div className="min-w-0">
              <p className="text-[13px]">{effect.label}</p>
              <p className="text-[11px] text-faint">{effect.description}</p>
            </div>
            <Switch
              checked={effect.enabled}
              label={effect.label}
              onChange={() => void flip(effect.id, !effect.enabled)}
            />
          </div>
        ))}
      </section>
    </div>
  );
}
