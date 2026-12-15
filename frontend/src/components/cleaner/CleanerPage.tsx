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

function statusLabel(status: CleanReport['receipts'][number]['status']): string {
  if (typeof status === 'string') return status;
  if ('failed' in status) return 'failed';
  return Object.keys(status)[0] ?? 'unknown';
}

export function CleanerPage() {
  const [selected, setSelected] = useState<Set<CleanTarget>>(new Set());
  const [plan, setPlan] = useState<CleanPlan | null>(null);
  const [batch, setBatch] = useState<CleanPlan[] | null>(null);
  const [reports, setReports] = useState<CleanReport[]>([]);
  const [quarantine, setQuarantine] = useState<QuarantineEntry[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [purgeOpen, setPurgeOpen] = useState(false);

  const refreshQuarantine = useCallback(() => {
    invoke<QuarantineEntry[]>('quarantine_list')
      .then(setQuarantine)
      .catch(() => setQuarantine([]));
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
    setReports([]);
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
      setReports([result]);
      setPlan(null);
      refreshQuarantine();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const previewBatch = async () => {
    const targets = CLEAN_TARGETS.filter((item) => selected.has(item.id));
    if (targets.length === 0) return;
    setBusy(true);
    setError(null);
    setReports([]);
    try {
      const plans: CleanPlan[] = [];
      for (const item of targets) {
        plans.push(await invoke<CleanPlan>('clean_plan', { target: item.id }));
      }
      setBatch(plans);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const confirmBatch = async () => {
    if (!batch) return;
    setBusy(true);
    try {
      const results: CleanReport[] = [];
      for (const item of batch) {
        results.push(await invoke<CleanReport>('clean_execute', { planId: item.planId }));
      }
      setReports(results);
      setBatch(null);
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

  const purgeQuarantine = async () => {
    try {
      await invoke('quarantine_purge');
      setPurgeOpen(false);
      refreshQuarantine();
    } catch (err) {
      setError(String(err));
    }
  };

  const selectedTargets = CLEAN_TARGETS.filter((item) => selected.has(item.id));

  return (
    <div className="flex flex-col gap-4">
      {error && (
        <div role="alert" className="callout callout-bad text-sm">
          {error}
        </div>
      )}

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
        {CLEAN_TARGETS.map((item) => (
          <section key={item.id} className="panel glass flex flex-col gap-3 p-5" aria-label={item.label}>
            <div className="flex items-start justify-between gap-3">
              <div className="min-w-0">
                <h2 className="text-[13px] font-medium">{item.label}</h2>
                <p className="mt-1 text-[10.5px] text-muted">{item.description}</p>
              </div>
              <label className="flex shrink-0 items-center gap-2 text-[10px] text-muted">
                <input
                  type="checkbox"
                  checked={selected.has(item.id)}
                  onChange={() => toggle(item.id)}
                  aria-label={`Select ${item.label} for batch cleaning`}
                />
                select
              </label>
            </div>
            {item.admin && (
              <p className="text-[10px]" style={{ color: 'var(--warn)' }}>
                Needs administrator rights; items it cannot access are skipped.
              </p>
            )}
            <button
              type="button"
              className="btn-ghost mt-auto self-start"
              onClick={() => void preview(item.id)}
              disabled={busy}
            >
              Preview
            </button>
          </section>
        ))}
      </div>

      <div className="flex flex-wrap items-center gap-3">
        <button
          type="button"
          className="btn-primary glow-sm"
          disabled={busy || selectedTargets.length === 0}
          onClick={() => void previewBatch()}
        >
          <Trash2 size={15} aria-hidden /> Clean selected ({selectedTargets.length})
        </button>
        <span className="flex items-center gap-1.5 text-[11px] text-muted">
          <ShieldCheck size={13} aria-hidden /> Files are quarantined for 30 days and can be
          restored.
        </span>
      </div>

      {reports.map((report) => (
        <section key={report.planId} className="panel glass p-5" aria-label="Clean result">
          <h2 className="text-[13px] font-medium">
            {targetLabel(report.target)} · freed {formatBytes(report.freedBytes)}
          </h2>
          <p className="mt-1 text-[10.5px] text-muted">
            {report.receipts.length} items
          </p>
          <ul className="mt-3 max-h-48 overflow-auto text-[11px]">
            {report.receipts.slice(0, 200).map((receipt, index) => (
              <li
                key={`${receipt.path}-${index}`}
                className="flex justify-between gap-3 border-b border-border/40 py-1"
              >
                <span className="truncate font-mono">{receipt.path}</span>
                <span
                  style={{
                    color: statusLabel(receipt.status) === 'failed' ? 'var(--bad)' : 'var(--good)',
                  }}
                >
                  {statusLabel(receipt.status)}
                </span>
              </li>
            ))}
          </ul>
        </section>
      ))}

      <section className="panel glass p-5" aria-label="Quarantine">
        <div className="flex items-center justify-between gap-3">
          <div>
            <h2 className="text-[13px] font-medium">Quarantine</h2>
            <p className="mt-1 text-[10.5px] text-muted">
              Recently cleaned files, restorable until they expire.
            </p>
          </div>
          {quarantine.length > 0 && (
            <button type="button" className="btn-ghost" onClick={() => setPurgeOpen(true)}>
              <Trash2 size={12} aria-hidden /> Empty quarantine
            </button>
          )}
        </div>
        {quarantine.length === 0 ? (
          <p className="mt-3 text-sm text-muted">Nothing in quarantine.</p>
        ) : (
          <ul className="mt-3 flex flex-col gap-2">
            {quarantine.slice(0, 100).map((entry) => (
              <li key={entry.id} className="flex items-center justify-between gap-3 text-sm">
                <span className="min-w-0">
                  <span className="block truncate font-mono text-[11px]">{entry.originalPath}</span>
                  <span className="text-[10px] text-muted">
                    {formatBytes(entry.sizeBytes)} · {relativeTime(entry.quarantinedAtMs)}
                  </span>
                </span>
                <button type="button" className="btn-ghost shrink-0" onClick={() => void restore(entry.id)}>
                  <RotateCcw size={11} aria-hidden /> Restore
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
        confirmLabel={
          plan?.target === 'recycleBin' ? 'Empty Recycle Bin' : `Clean ${plan ? formatBytes(plan.totalBytes) : ''}`
        }
        busy={busy}
        onCancel={() => setPlan(null)}
        onConfirm={() => void confirm()}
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

      <ConfirmDialog
        open={batch !== null}
        title={`Clean ${batch?.length ?? 0} categories?`}
        tone={batch?.some((item) => item.target === 'recycleBin') ? 'danger' : 'default'}
        confirmLabel="Clean all"
        busy={busy}
        onCancel={() => setBatch(null)}
        onConfirm={() => void confirmBatch()}
        body={
          <div className="flex flex-col gap-2">
            <p>Every selected category runs in order. Files go to quarantine where possible.</p>
            <ul className="text-xs">
              {batch?.map((item) => (
                <li key={item.planId} className="flex justify-between border-b border-border/40 py-1">
                  <span>{targetLabel(item.target)}</span>
                  <span className="text-muted">
                    {item.files.length} files · {formatBytes(item.totalBytes)}
                  </span>
                </li>
              ))}
            </ul>
          </div>
        }
      />

      <ConfirmDialog
        open={purgeOpen}
        title="Empty the quarantine?"
        tone="danger"
        confirmLabel="Delete permanently"
        busy={busy}
        onCancel={() => setPurgeOpen(false)}
        onConfirm={() => void purgeQuarantine()}
        body={
          <p>
            {quarantine.length} quarantined item{quarantine.length === 1 ? '' : 's'} will be deleted
            permanently. They can no longer be restored.
          </p>
        }
      />
    </div>
  );
}
