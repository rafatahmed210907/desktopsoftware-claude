import { Power } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import type { StartupEntry, StartupLocation } from '../../types/maintenance';

const LOCATION_LABEL: Record<StartupLocation, string> = {
  currentUserRun: 'Your account · registry',
  machineRun: 'All users · registry',
  userStartupFolder: 'Your account · Startup folder',
};

export function StartupPage() {
  const [entries, setEntries] = useState<StartupEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState<string | null>(null);

  const load = useCallback(() => {
    invoke<StartupEntry[]>('startup_list')
      .then(setEntries)
      .catch((err) => setError(String(err)));
  }, []);

  useEffect(load, [load]);

  const toggle = async (entry: StartupEntry) => {
    setPending(entry.id);
    setError(null);
    try {
      await invoke('startup_set', { id: entry.id, enabled: !entry.enabled });
      load();
    } catch (err) {
      setError(String(err));
    } finally {
      setPending(null);
    }
  };

  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm text-muted">
        Programs that start with Windows. Disabling moves the entry to a backup location, so it can be
        re-enabled here at any time.
      </p>
      {error && (
        <div role="alert" className="panel border p-4 text-sm" style={{ borderColor: 'var(--bad)' }}>
          {error}
        </div>
      )}
      <section className="panel glass divide-y divide-border/40 p-2" aria-label="Startup entries">
        {entries === null && <p className="p-4 text-sm text-muted">Reading startup entries…</p>}
        {entries?.length === 0 && <p className="p-4 text-sm text-muted">No startup entries found.</p>}
        {entries?.map((entry) => (
          <div key={entry.id} className="flex items-center gap-4 p-3">
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-2">
                <span className="truncate text-sm font-medium">{entry.name}</span>
                {entry.requiresAdmin && (
                  <span className="rounded border border-border px-1.5 text-[10px] text-muted" title="Changing this needs administrator rights">
                    admin
                  </span>
                )}
                {!entry.enabled && (
                  <span className="rounded px-1.5 text-[10px]" style={{ background: 'var(--surface-2)' }}>
                    disabled
                  </span>
                )}
              </div>
              <p className="truncate font-mono text-xs text-muted" title={entry.command}>
                {entry.command}
              </p>
              <p className="text-[11px] text-muted">{LOCATION_LABEL[entry.location]}</p>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={entry.enabled}
              aria-label={`${entry.enabled ? 'Disable' : 'Enable'} ${entry.name}`}
              disabled={entry.requiresAdmin || pending === entry.id}
              title={entry.requiresAdmin ? 'Requires administrator rights' : undefined}
              onClick={() => toggle(entry)}
              className="flex h-6 w-11 shrink-0 items-center rounded-full px-0.5 transition-colors disabled:opacity-40"
              style={{ background: entry.enabled ? 'var(--accent)' : 'var(--surface-2)' }}
            >
              <span
                className={`flex h-5 w-5 items-center justify-center rounded-full bg-white text-black transition-transform ${
                  entry.enabled ? 'translate-x-5' : 'translate-x-0'
                }`}
              >
                <Power size={11} aria-hidden />
              </span>
            </button>
          </div>
        ))}
      </section>
    </div>
  );
}
