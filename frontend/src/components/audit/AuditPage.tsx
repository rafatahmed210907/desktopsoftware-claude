import { useCallback, useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import type { AuditEntry, AuditOutcome } from '../../types/maintenance';

const OUTCOME_TONE: Record<AuditOutcome, string> = {
  success: 'var(--good)',
  failure: 'var(--bad)',
  cancelled: 'var(--muted)',
  denied: 'var(--warn)',
};

const OPERATIONS = [
  { id: '', label: 'All' },
  { id: 'cleaner', label: 'Cleaner' },
  { id: 'quarantine', label: 'Quarantine' },
  { id: 'startup', label: 'Startup' },
  { id: 'debloat', label: 'Debloat' },
  { id: 'power', label: 'Power' },
  { id: 'visual', label: 'Visual effects' },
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
  return unit === 0 ? `${size} B` : `${size.toFixed(1)} ${units[unit]}`;
}

function humanizeDetail(detail: string): string {
  return detail.replace(/(\d+) bytes/gi, (_, count: string) => humanBytes(Number(count)));
}

export function AuditPage() {
  const [entries, setEntries] = useState<AuditEntry[] | null>(null);
  const [operation, setOperation] = useState('');
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    invoke<AuditEntry[]>('audit_list', { limit: 500, operation: operation || null })
      .then(setEntries)
      .catch((err) => setError(String(err)));
  }, [operation]);

  useEffect(load, [load]);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-2">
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
        <span className="ml-auto text-[13px] text-muted">
          Target paths are stored as keyed hashes, never in clear text.
        </span>
      </div>

      {error && (
        <div role="alert" className="panel border p-4 text-[14px]" style={{ borderColor: 'var(--bad)' }}>
          {error}
        </div>
      )}

      <section className="panel glass overflow-hidden p-0" aria-label="Audit log">
        <table className="w-full text-left text-[13px]">
          <thead className="border-b border-border/40 text-muted">
            <tr>
              <th className="p-3 font-medium">Time</th>
              <th className="p-3 font-medium">Operation</th>
              <th className="p-3 font-medium">Phase</th>
              <th className="p-3 font-medium">Privilege</th>
              <th className="p-3 font-medium">Outcome</th>
              <th className="p-3 font-medium">Detail</th>
            </tr>
          </thead>
          <tbody>
            {entries === null && (
              <tr>
                <td className="p-3 text-muted" colSpan={6}>
                  Loading…
                </td>
              </tr>
            )}
            {entries?.length === 0 && (
              <tr>
                <td className="p-3 text-muted" colSpan={6}>
                  No audit entries yet. Actions such as cleaning or toggling startup items are recorded here.
                </td>
              </tr>
            )}
            {entries?.map((entry) => (
              <tr key={entry.id} className="border-b border-border/20 hover:bg-surface-2/40">
                <td className="whitespace-nowrap p-3 text-muted">{new Date(entry.atMs).toLocaleString()}</td>
                <td className="p-3 font-mono">{entry.operation}</td>
                <td className="p-3 text-muted">{entry.phase}</td>
                <td className="p-3 text-muted">{entry.privilege}</td>
                <td className="p-3 font-medium" style={{ color: OUTCOME_TONE[entry.outcome] }}>
                  {entry.outcome}
                </td>
                <td
                  className="max-w-96 truncate p-3 text-muted"
                  title={humanizeDetail(entry.detail)}
                >
                  {humanizeDetail(entry.detail)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
    </div>
  );
}
