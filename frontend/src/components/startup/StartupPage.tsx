import { FolderSearch, Plus, Power, Trash2, X } from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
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
  const [filter, setFilter] = useState('');
  const [adding, setAdding] = useState(false);
  const [newName, setNewName] = useState('');
  const [newCommand, setNewCommand] = useState('');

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

  const remove = async (entry: StartupEntry) => {
    setPending(entry.id);
    setError(null);
    try {
      await invoke('startup_delete', { id: entry.id });
      load();
    } catch (err) {
      setError(String(err));
    } finally {
      setPending(null);
    }
  };

  const reveal = async (entry: StartupEntry) => {
    try {
      await invoke('startup_reveal', { id: entry.id });
    } catch (err) {
      setError(String(err));
    }
  };

  const add = async () => {
    setError(null);
    try {
      await invoke('startup_add', { name: newName, command: newCommand });
      setNewName('');
      setNewCommand('');
      setAdding(false);
      load();
    } catch (err) {
      setError(String(err));
    }
  };

  const filtered = useMemo(() => {
    const query = filter.toLowerCase();
    return (entries ?? []).filter(
      (entry) =>
        query.length === 0 ||
        entry.name.toLowerCase().includes(query) ||
        entry.command.toLowerCase().includes(query),
    );
  }, [entries, filter]);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-3">
        <p className="min-w-56 flex-1 text-[12px] text-muted">
          The same entries Task Manager shows. Toggles write the system
          StartupApproved flags; nothing is deleted unless you ask.
        </p>
        <input
          type="search"
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
          placeholder="Filter entries…"
          aria-label="Filter startup entries"
          className="w-56 rounded-lg border border-border bg-surface px-3 py-1.5 text-[12px] outline-none focus-visible:ring-2 focus-visible:ring-accent"
        />
        <button type="button" className="btn-primary" onClick={() => setAdding((value) => !value)}>
          {adding ? <X size={13} aria-hidden /> : <Plus size={13} aria-hidden />}
          {adding ? 'Cancel' : 'Add app'}
        </button>
      </div>

      {adding && (
        <div className="panel glass flex flex-wrap items-end gap-3 p-4">
          <label className="flex min-w-40 flex-1 flex-col gap-1 text-[11px] text-muted">
            Name
            <input
              value={newName}
              onChange={(event) => setNewName(event.target.value)}
              placeholder="My app"
              className="rounded-lg border border-border bg-surface px-3 py-1.5 text-[12px] text-text outline-none focus-visible:ring-2 focus-visible:ring-accent"
            />
          </label>
          <label className="flex min-w-56 flex-[2] flex-col gap-1 text-[11px] text-muted">
            Command
            <input
              value={newCommand}
              onChange={(event) => setNewCommand(event.target.value)}
              placeholder={'C:\\Program Files\\App\\app.exe'}
              className="rounded-lg border border-border bg-surface px-3 py-1.5 font-mono text-[12px] text-text outline-none focus-visible:ring-2 focus-visible:ring-accent"
            />
          </label>
          <button
            type="button"
            className="btn-primary"
            disabled={!newName.trim() || !newCommand.trim()}
            onClick={() => void add()}
          >
            Add entry
          </button>
        </div>
      )}

      {error && (
        <div role="alert" className="panel p-4 text-sm" style={{ borderColor: 'var(--bad)' }}>
          {error}
        </div>
      )}

      <section className="panel glass overflow-hidden" aria-label="Startup entries">
        <div className="grid items-center gap-3 border-b border-border px-4 py-2 text-[10px] uppercase tracking-[0.12em] text-faint" style={{ gridTemplateColumns: 'minmax(0,1fr) 90px 120px' }}>
          <span>Program</span>
          <span className="text-center">Enabled</span>
          <span className="text-right">Actions</span>
        </div>

        {entries === null && <p className="p-4 text-sm text-muted">Reading startup entries…</p>}
        {entries?.length === 0 && <p className="p-4 text-sm text-muted">No startup entries found.</p>}
        {entries !== null && filtered.length === 0 && entries.length > 0 && (
          <p className="p-4 text-sm text-muted">No entry matches “{filter}”.</p>
        )}

        {filtered.map((entry) => (
          <div
            key={entry.id}
            className="grid items-center gap-3 border-b border-border/40 px-4 py-2.5 transition-colors last:border-b-0 hover:bg-surface-2"
            style={{ gridTemplateColumns: 'minmax(0,1fr) 90px 120px' }}
          >
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <span className="truncate text-[13px] font-medium">{entry.name}</span>
                {entry.requiresAdmin && (
                  <span className="rounded border border-border px-1.5 text-[9px] uppercase tracking-wide text-muted" title="Changing this needs administrator rights">
                    admin
                  </span>
                )}
                {!entry.enabled && (
                  <span className="rounded bg-surface-2 px-1.5 text-[9px] uppercase tracking-wide text-muted">
                    disabled
                  </span>
                )}
              </div>
              <p className="truncate font-mono text-[10px] text-muted" title={entry.command}>
                {entry.command}
              </p>
              <p className="text-[10px] text-faint">{LOCATION_LABEL[entry.location]}</p>
            </div>

            <div className="flex justify-center">
              <button
                type="button"
                role="switch"
                aria-checked={entry.enabled}
                aria-label={`${entry.enabled ? 'Disable' : 'Enable'} ${entry.name}`}
                disabled={pending === entry.id}
                onClick={() => void toggle(entry)}
                className="relative h-5 w-9 shrink-0 rounded-full p-0.5 transition-colors disabled:opacity-40"
                style={{ background: entry.enabled ? 'var(--accent)' : 'var(--surface-2)' }}
              >
                <span
                  className={`flex h-4 w-4 items-center justify-center rounded-full transition-transform ${
                    entry.enabled
                      ? 'translate-x-4 bg-[var(--on-accent)] text-[var(--accent)]'
                      : 'translate-x-0 bg-white text-black'
                  }`}
                >
                  <Power size={9} aria-hidden />
                </span>
              </button>
            </div>

            <div className="flex items-center justify-end gap-1">
              <button
                type="button"
                title="Open in File Explorer"
                aria-label={`Open ${entry.name} in File Explorer`}
                className="rounded-md p-1.5 text-muted transition-colors hover:bg-surface-2 hover:text-text"
                onClick={() => void reveal(entry)}
              >
                <FolderSearch size={13} aria-hidden />
              </button>
              <button
                type="button"
                title="Remove entry"
                aria-label={`Remove ${entry.name}`}
                disabled={pending === entry.id}
                className="rounded-md p-1.5 text-muted transition-colors hover:bg-surface-2 disabled:opacity-40"
                style={{ color: 'var(--muted)' }}
                onMouseEnter={(event) => (event.currentTarget.style.color = 'var(--bad)')}
                onMouseLeave={(event) => (event.currentTarget.style.color = 'var(--muted)')}
                onClick={() => void remove(entry)}
              >
                <Trash2 size={13} aria-hidden />
              </button>
            </div>
          </div>
        ))}
      </section>
    </div>
  );
}
