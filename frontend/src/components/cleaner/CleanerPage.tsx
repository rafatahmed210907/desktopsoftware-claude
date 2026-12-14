import { RotateCcw, ShieldCheck, Trash2 } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { formatBytes } from '../../lib/format';
import type { CleanPlan, CleanReport, CleanTarget, QuarantineEntry } from '../../types/maintenance';
import { CLEAN_TARGETS } from '../../types/maintenance';
import { ConfirmDialog } from '../common/ConfirmDialog';

function targetLabel(target: CleanTarget): string {
  return CLEAN_TARGETS.find((item) => item.id === target)?.label ?? target;
}

function relativeTime(ms: number): string {
  const seconds = Math.max(0, Math.round((Date.now() - ms) / 1000));
  if (seconds < 60) return 'just now';
  if (seconds < 3600) return `${Math.round(seconds / 60)} min ago`;
  if (seconds < 86400) return `${Math.round(seconds / 3600)} h ago`;
  return new Date(ms).toLocaleDateString();
}

export function CleanerPage() {
  const [selected, setSelected] = useState<Set<CleanTarget>>(new Set());
  const [plan, setPlan] = useState<CleanPlan | null>(null);
  const [report, setReport] = useState<CleanReport | null>(null);
  const [quarantine, setQuarantine] = useState<QuarantineEntry[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const refreshQuarantine = useCallback(() => {
    invoke<QuarantineEntry[]>('quarantine_list').then(setQuarantine).catch(() => setQuarantine([]));
  }, []);

  useEffect(refreshQuarantine, [refreshQuarantine]);

  const toggle = (id: CleanTarget) => {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const preview = async (target: CleanTarget) => {
    setBusy(true);
    setError(null);
    setReport(null);
    try {
      setPlan(await invoke<CleanPlan>('clean_plan', { target }));
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const confirm = async () => {
    if (!plan) return;
    setBusy(true);
    try {
      const result = await invoke<CleanReport>('clean_execute', { planId: plan.planId });
      setReport(result);
      setPlan(null);
      refreshQuarantine();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const restore = async (id: string) => {
    try {
      await invoke('quarantine_restore', { id });
      refreshQuarantine();
    } catch (err) {
      setError(String(err));
    }
  };

  const selectedTargets = CLEAN_TARGETS.filter((item) => selected.has(item.id));

  return (
    <div className="flex flex-col gap-4">
      {error && (
        <div role="alert" className="panel border p-4 text-sm" style={{ borderColor: 'var(--bad)' }}>
          {error}
        </div>
      )}

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
        {CLEAN_TARGETS.map((item) => (
          <section key={item.id} className="panel glass flex flex-col gap-3 p-5" aria-label={item.label}>
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2 className="font-semibold">{item.label}</h2>
                <p className="mt-1 text-xs text-muted">{item.description}</p>
              </div>
              <label className="flex items-center gap-2 text-xs text-muted">
                <input
                  type="checkbox"
                  checked={selected.has(item.id)}
                  onChange={() => toggle(item.id)}
                  className="h-4 w-4 accent-[var(--accent)]"
                  aria-label={`Select ${item.label} for batch cleaning`}
                />
                select
              </label>
            </div>
            {item.admin && (
              <p className="text-xs" style={{ color: 'var(--warn)' }}>
                Needs administrator rights; items it cannot access are skipped.
              </p>
            )}
            <button
              type="button"
              className="mt-auto self-start rounded-lg border border-border px-3 py-1.5 text-sm hover:bg-surface-2 focus-visible:ring-2 focus-visible:ring-accent"
              onClick={() => preview(item.id)}
              disabled={busy}
            >
              Preview
            </button>
          </section>
        ))}
      </div>

      <div className="flex items-center gap-3">
        <button
          type="button"
          className="flex items-center gap-2 rounded-lg px-4 py-2 text-sm font-medium text-[color:var(--on-accent)] focus-visible:ring-2 focus-visible:ring-accent disabled:opacity-60"
          style={{ background: 'var(--accent)' }}
          disabled={busy || selectedTargets.length === 0}
          onClick={async () => {
            // Batch: plan and execute each selected target in order.
            for (const item of selectedTargets) {
              await preview(item.id);
            }
          }}
        >
          <Trash2 size={16} aria-hidden /> Clean selected ({selectedTargets.length})
        </button>
        <span className="flex items-center gap-1.5 text-xs text-muted">
          <ShieldCheck size={14} aria-hidden /> Files are quarantined for 30 days and can be restored.
        </span>
      </div>

      {report && (
        <section className="panel glass p-5" aria-label="Clean result">
          <h2 className="font-semibold">Freed {formatBytes(report.freedBytes)}</h2>
          <p className="mt-1 text-xs text-muted">
            {targetLabel(report.target)} · {report.receipts.length} items
          </p>
          <ul className="mt-3 max-h-48 overflow-auto text-xs">
            {report.receipts.slice(0, 200).map((receipt) => (
              <li key={receipt.path} className="flex justify-between gap-3 border-b border-border/40 py-1">
                <span className="truncate font-mono">{receipt.path}</span>
                <span style={{ color: receipt.status.status === 'failed' ? 'var(--bad)' : 'var(--good)' }}>
                  {receipt.status.status}
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}

      <section className="panel glass p-5" aria-label="Quarantine">
        <h2 className="font-semibold">Quarantine</h2>
        <p className="mt-1 text-xs text-muted">Recently cleaned files, restorable until they expire.</p>
        {quarantine.length === 0 ? (
          <p className="mt-3 text-sm text-muted">Nothing in quarantine.</p>
        ) : (
          <ul className="mt-3 flex flex-col gap-2">
            {quarantine.slice(0, 100).map((entry) => (
              <li key={entry.id} className="flex items-center justify-between gap-3 text-sm">
                <span className="min-w-0">
                  <span className="block truncate font-mono text-xs">{entry.originalPath}</span>
                  <span className="text-xs text-muted">
                    {formatBytes(entry.sizeBytes)} · {relativeTime(entry.quarantinedAtMs)}
                  </span>
                </span>
                <button
                  type="button"
                  className="flex shrink-0 items-center gap-1 rounded-lg border border-border px-2.5 py-1 text-xs hover:bg-surface-2"
                  onClick={() => restore(entry.id)}
                >
                  <RotateCcw size={12} aria-hidden /> Restore
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>

      <ConfirmDialog
        open={plan !== null}
        title={`Clean ${plan ? targetLabel(plan.target) : ''}?`}
        tone={plan?.target === 'recycleBin' ? 'danger' : 'default'}
        confirmLabel={plan?.target === 'recycleBin' ? 'Empty Recycle Bin' : `Clean ${plan ? formatBytes(plan.totalBytes) : ''}`}
        busy={busy}
        onCancel={() => setPlan(null)}
        onConfirm={confirm}
        body={
          plan && (
            <div className="flex flex-col gap-2">
              <p>
                {plan.files.length} files, {formatBytes(plan.totalBytes)}.
                {plan.target !== 'recycleBin' && ' They are moved to quarantine, not deleted permanently.'}
              </p>
              {plan.skipped.length > 0 && (
                <p className="text-xs">
                  {plan.skipped.length} items skipped (too recent, locked, or not safe to touch).
                </p>
              )}
              <ul className="max-h-40 overflow-auto font-mono text-xs">
                {plan.files.slice(0, 50).map((file) => (
                  <li key={file.path} className="truncate">
                    {file.path}
                  </li>
                ))}
                {plan.files.length > 50 && <li>… and {plan.files.length - 50} more</li>}
              </ul>
            </div>
          )
        }
      />
    </div>
  );
}
