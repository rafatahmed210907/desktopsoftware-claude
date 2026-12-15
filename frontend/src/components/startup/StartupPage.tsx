import { FolderSearch, Plus, Trash2, X } from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { cachedInvoke, invalidate } from '../../lib/cache';
import { invoke } from '../../lib/bridge';
import { notify } from '../../stores/notificationStore';
import type { StartupEntry, StartupLocation } from '../../types/maintenance';
import { Switch } from '../common/Switch';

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
    cachedInvoke<StartupEntry[]>('startup_list', undefined, 10_000)
      .then(setEntries)
      .catch((err) => setError(String(err)));
  }, []);

  useEffect(load, [load]);

  const refresh = () => {
    invalidate('startup_list');
    load();
  };

  const toggle = async (entry: StartupEntry) => {
    setPending(entry.id);
    setError(null);
    try {
      await invoke('startup_set', { id: entry.id, enabled: !entry.enabled });
      notify('medium', `${entry.name} ${entry.enabled ? 'disabled' : 'enabled'}`, 'Startup change applied.');
      refresh();
    } catch (err) {
      setError(String(err));
      notify('high', 'Startup change failed', String(err));
    } finally {
      setPending(null);
    }
  };

  const remove = async (entry: StartupEntry) => {
    setPending(entry.id);
    setError(null);
    try {
      await invoke('startup_delete', { id: entry.id });
      notify('medium', 'Startup entry removed', entry.name);
      refresh();
    } catch (err) {
      setError(String(err));
      notify('high', 'Could not remove the entry', String(err));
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
      notify('medium', 'Startup entry added', newName);
      setNewName('');
      setNewCommand('');
      setAdding(false);
      refresh();
    } catch (err) {
      setError(String(err));
      notify('high', 'Could not add the entry', String(err));
    }
  };

  const filtered = useMemo(() => {
    const query = filter.toLowerCase();
    return (entries ?? []).filter(
      (entry) =>
        query.length === 0 ||
        entry.name.toLowerCase().includes(query) ||
        entry.command.toLowerCase().includes(query) ||
        entry.id.toLowerCase().includes(query),
    );
  }, [entries, filter]);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-3">
        <p className="min-w-56 flex-1 text-[13px] text-muted">
          The same entries Task Manager shows. Toggles write the system StartupApproved flags;
          nothing is deleted unless you ask.
        </p>
        <input
          type="search"
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
          placeholder="Filter entries…"
          aria-label="Filter startup entries"
          className="w-56 rounded-lg border border-border bg-surface px-3 py-1.5 text-[13px] outline-none focus-visible:ring-2 focus-visible:ring-accent"
        />
        <button type="button" className="btn-primary glow-sm" onClick={() => setAdding((value) => !value)}>
          {adding ? <X size={13} aria-hidden /> : <Plus size={13} aria-hidden />}
          {adding ? 'Cancel' : 'Add app'}
        </button>
      </div>

      {adding && (
        <div className="panel glass flex flex-wrap items-end gap-3 p-4">
          <label className="flex min-w-40 flex-1 flex-col gap-1 text-[12px] text-muted">
            Name
            <input
              value={newName}
              onChange={(event) => setNewName(event.target.value)}
              placeholder="My app"
              className="rounded-lg border border-border bg-surface px-3 py-1.5 text-[13px] text-text outline-none focus-visible:ring-2 focus-visible:ring-accent"
            />
          </label>
          <label className="flex min-w-56 flex-[2] flex-col gap-1 text-[12px] text-muted">
            Command
            <input
              value={newCommand}
              onChange={(event) => setNewCommand(event.target.value)}
              placeholder={'C:\\Program Files\\App\\app.exe'}
              className="rounded-lg border border-border bg-surface px-3 py-1.5 font-mono text-[13px] text-text outline-none focus-visible:ring-2 focus-visible:ring-accent"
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
        <div role="alert" className="callout callout-bad text-[14px]">
          {error}
        </div>
      )}

      {entries === null && <p className="text-[14px] text-muted">Reading startup entries…</p>}
      {entries?.length === 0 && <p className="text-[14px] text-muted">No startup entries found.</p>}
      {entries !== null && filtered.length === 0 && entries.length > 0 && (
        <p className="text-[14px] text-muted">No entry matches “{filter}”.</p>
      )}

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
        {filtered.map((entry) => (
          <article key={entry.id} className="panel glass flex flex-col gap-3 p-4" aria-label={entry.name}>
            <div className="flex items-start justify-between gap-2">
              <div className="flex min-w-0 flex-wrap items-center gap-2">
                <h2 className="truncate text-[13px] font-medium">{entry.name}</h2>
                {entry.requiresAdmin && (
                  <span className="rounded border border-border px-1.5 text-[10px] uppercase tracking-wide text-muted">
                    admin
                  </span>
                )}
                {!entry.enabled && (
                  <span className="rounded bg-surface-2 px-1.5 text-[10px] uppercase tracking-wide text-muted">
                    disabled
                  </span>
                )}
              </div>
            </div>
            <p className="line-clamp-2 break-all font-mono text-[11px] text-muted" title={entry.command}>
              {entry.command}
            </p>
            <p className="text-[11px] text-faint">{LOCATION_LABEL[entry.location]}</p>
            <div className="mt-auto flex items-center justify-between border-t border-border/60 pt-3">
              <Switch
                checked={entry.enabled}
                disabled={pending === entry.id}
                label={`${entry.enabled ? 'Disable' : 'Enable'} ${entry.name}`}
                onChange={() => void toggle(entry)}
              />
              <div className="flex items-center gap-1">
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
                  className="rounded-md p-1.5 text-muted transition-colors hover:bg-surface-2 hover:text-[color:var(--bad)] disabled:opacity-40"
                  onClick={() => void remove(entry)}
                >
                  <Trash2 size={13} aria-hidden />
                </button>
              </div>
            </div>
          </article>
        ))}
      </div>
    </div>
  );
}
