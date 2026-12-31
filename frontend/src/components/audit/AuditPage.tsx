import { locale, decimal } from '../../lang/say';
import { useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import type { AuditEntry, AuditOutcome } from '../../types/maintenance';

const OUTCOME_TONE: Record<AuditOutcome, string> = {
  success: 'var(--good)',
  failure: 'var(--bad)',
  cancelled: 'var(--muted)',
  denied: 'var(--warn)',
};

/** The first part of each operation the shell records ("cleaner.execute"). */
const OPERATIONS = [
  { id: '', label: 'All' },
  { id: 'cleaner.', label: 'Cleaner' },
  { id: 'quarantine.', label: 'Quarantine' },
  { id: 'files.', label: 'Files' },
  { id: 'debloat.', label: 'Debloat' },
  { id: 'startup.', label: 'Startup' },
  { id: 'signin.', label: 'Start as administrator' },
  { id: 'power.', label: 'Power' },
  { id: 'visual_effects.', label: 'Visual effects' },
  { id: 'process.', label: 'Processes' },
  { id: 'service.', label: 'Services' },
  { id: 'drivers.', label: 'Drivers' },
  { id: 'widgets.', label: 'Widgets' },
  { id: 'system.', label: 'Restore points' },
];

/** Human-readable size so old entries full of raw byte counts stay readable. */
function humanBytes(value: number): string {
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let size = value;
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit += 1;
  }
  return unit === 0 ? `${size} B` : `${decimal(size, 1)} ${units[unit]}`;
}

function humanizeDetail(detail: string): string {
  return detail.replace(/(\d+) bytes/gi, (_, count: string) => humanBytes(Number(count)));
}

export function AuditPage() {
  const [entries, setEntries] = useState<AuditEntry[] | null>(null);
  const [operation, setOperation] = useState('');
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    // The answer to an older filter can arrive after the one to a newer.
    let replaced = false;
    setError(null);
    invoke<AuditEntry[]>('audit_list', { limit: 500, operation: operation || null })
      .then((list) => !replaced && setEntries(list))
      .catch((err) => !replaced && setError(messageOf(err)));
    return () => {
      replaced = true;
    };
  }, [operation]);

  const chosen = OPERATIONS.find((item) => item.id === operation)?.label;

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-2" role="group" aria-label="Show">
        {OPERATIONS.map((item) => (
          <button
            key={item.id}
            type="button"
            onClick={() => setOperation(item.id)}
            aria-pressed={operation === item.id}
            className={`rounded-full border px-3 py-1 text-[13px] transition-colors ${
              operation === item.id ? 'border-transparent text-[color:var(--on-accent)]' : 'border-border text-muted hover:bg-surface-2'
            }`}
            style={operation === item.id ? { background: 'var(--accent)' } : undefined}
          >
            {item.label}
          </button>
        ))}
      </div>

      {error && (
        <div role="alert" className="callout callout-bad text-[13px]">
          {error}
        </div>
      )}

      <section className="panel glass overflow-hidden p-0" aria-label="Audit log">
        <div className="overflow-x-auto" tabIndex={0} role="group" aria-label="Audit log table, scrolls sideways">
          <table className="w-full text-left text-[13px]">
            <thead className="border-b border-border text-muted">
              <tr className="whitespace-nowrap">
                <th className="p-3 font-medium">Time</th>
                <th className="p-3 font-medium">Operation</th>
                <th className="p-3 font-medium">Phase</th>
                <th className="p-3 font-medium">Privilege</th>
                <th className="p-3 font-medium">Outcome</th>
                <th className="p-3 font-medium">Detail</th>
              </tr>
            </thead>
            <tbody>
              {entries === null && !error && (
                <tr>
                  <td className="p-3 text-muted" colSpan={6}>
                    Loading…
                  </td>
                </tr>
              )}
              {entries?.length === 0 && (
                <tr>
                  <td className="p-3 text-muted" colSpan={6}>
                    {operation ? `Nothing recorded for ${chosen} yet.` : 'Nothing recorded yet. Actions such as cleaning or changing startup apps are listed here.'}
                  </td>
                </tr>
              )}
              {entries?.map((entry) => (
                <tr key={entry.id} className="whitespace-nowrap border-b border-border hover:bg-[var(--hover)]">
                  <td className="p-3 text-muted">{new Date(entry.atMs).toLocaleString(locale())}</td>
                  <td className="p-3 font-mono">{entry.operation}</td>
                  <td className="p-3 text-muted">{entry.phase}</td>
                  <td className="p-3 text-muted">{entry.privilege}</td>
                  <td className="p-3 font-medium" style={{ color: OUTCOME_TONE[entry.outcome] }}>
                    {entry.outcome}
                  </td>
                  <td className="selectable p-3 text-muted">{humanizeDetail(entry.detail)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
      <p className="text-[12px] text-faint">File and registry paths are stored as keyed hashes, never in clear text.</p>
    </div>
  );
}
