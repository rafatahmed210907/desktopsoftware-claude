import { FileWarning, RotateCcw, ShieldCheck, Trash2 } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { formatBytes } from '../../lib/format';
import { notify } from '../../stores/notificationStore';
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

/** Summary of a set of clean reports for notifications. */
function summarize(reports: CleanReport[]): { freed: number; failed: boolean } {
  return {
    freed: reports.reduce((sum, report) => sum + report.freedBytes, 0),
    failed: reports.some((report) =>
      report.receipts.some((receipt) => statusLabel(receipt.status) === 'failed'),
    ),
  };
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
  /** Progress of a permanent delete: done of total. */
  const [deleting, setDeleting] = useState<{ done: number; total: number } | null>(null);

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

  const publishReports = (results: CleanReport[]) => {
    setReports(results);
    const { freed, failed } = summarize(results);
    if (failed) {
      notify('high', 'Cleaning finished with errors', 'Some items could not be removed - check the report below.');
    } else {
      notify('low', 'Cleaning complete', `${formatBytes(freed)} reclaimed.`);
    }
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
      publishReports([result]);
      setPlan(null);
      refreshQuarantine();
    } catch (err) {
      setError(String(err));
      notify('high', 'Cleaning failed', String(err));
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
    const results: CleanReport[] = [];
    try {
      for (const item of batch) {
        results.push(await invoke<CleanReport>('clean_execute', { planId: item.planId }));
      }
      publishReports(results);
      setBatch(null);
      refreshQuarantine();
    } catch (err) {
      setError(String(err));
      notify('high', 'Batch cleaning failed', String(err));
    } finally {
      setBusy(false);
    }
  };

  const restore = async (id: string) => {
    try {
      await invoke('quarantine_restore', { id });
      notify('low', 'File restored', 'It is back at its original location.');
      refreshQuarantine();
    } catch (err) {
      setError(String(err));
      notify('high', 'Restore failed', String(err));
    }
  };

  const deleteEntry = async (entry: QuarantineEntry) => {
    try {
      await invoke('quarantine_delete', { id: entry.id });
      notify('medium', 'Quarantined file deleted', formatBytes(entry.sizeBytes));
      refreshQuarantine();
    } catch (err) {
      setError(String(err));
      notify('high', 'Delete failed', String(err));
    }
  };

  /** Deletes everything with visible progress (done / total, percent). */
  const purgeQuarantine = async () => {
    setPurgeOpen(false);
    const entries = [...quarantine];
    if (entries.length === 0) return;
    setDeleting({ done: 0, total: entries.length });
    let failures = 0;
    for (const [index, entry] of entries.entries()) {
      try {
        await invoke('quarantine_delete', { id: entry.id });
      } catch {
        failures += 1;
      }
      setDeleting({ done: index + 1, total: entries.length });
    }
    setDeleting(null);
    refreshQuarantine();
    if (failures > 0) {
      notify('medium', 'Quarantine emptied with errors', `${failures} item(s) could not be deleted.`);
    } else {
      notify('medium', 'Quarantine emptied', `${entries.length} item(s) deleted permanently.`);
    }
  };

  const selectedTargets = CLEAN_TARGETS.filter((item) => selected.has(item.id));
  const deletePercent = deleting ? Math.round((deleting.done / Math.max(deleting.total, 1)) * 100) : 0;

  return (
    <div className="flex flex-col gap-4">
      {error && (
        <div role="alert" className="callout callout-bad text-[14px]">
          {error}
        </div>
      )}

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
        {CLEAN_TARGETS.map((item) => (
          <section key={item.id} className="panel glass flex flex-col gap-3 p-5" aria-label={item.label}>
            <div className="flex items-start justify-between gap-3">
              <div className="min-w-0">
                <h2 className="text-[13px] font-medium">{item.label}</h2>
                <p className="mt-1 text-[12px] text-muted">{item.description}</p>
              </div>
              <label className="flex shrink-0 items-center gap-2 text-[12px] text-muted">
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
              <p className="text-[12px]" style={{ color: 'var(--warn)' }}>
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
        <span className="flex items-center gap-1.5 text-[12.5px] text-muted">
          <ShieldCheck size={13} aria-hidden /> Files are quarantined for 30 days and can be
          restored.
        </span>
      </div>

      {reports.length > 0 && (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
          {reports.map((report) => {
            const failed = report.receipts.filter(
              (receipt) => statusLabel(receipt.status) === 'failed',
            ).length;
            return (
              <section
                key={report.planId}
                className="panel glass flex flex-col gap-2 p-4"
                aria-label="Clean result"
              >
                <div className="flex items-center justify-between gap-2">
                  <h2 className="text-[13.5px] font-medium">{targetLabel(report.target)}</h2>
                  <span
                    className="rounded border px-1.5 text-[10px] uppercase"
                    style={{
                      color: failed > 0 ? 'var(--bad)' : 'var(--good)',
                      borderColor: failed > 0 ? 'var(--bad)' : 'var(--good)',
                    }}
                  >
                    {failed > 0 ? `${failed} failed` : 'done'}
                  </span>
                </div>
                <p className="text-[12px] text-muted">
                  Freed {formatBytes(report.freedBytes)} · {report.receipts.length} items
                </p>
                <ul className="max-h-32 overflow-auto text-[11.5px]">
                  {report.receipts.slice(0, 60).map((receipt, index) => (
                    <li
                      key={`${receipt.path}-${index}`}
                      className="flex justify-between gap-3 border-b border-border/40 py-0.5"
                    >
                      <span className="truncate font-mono">{receipt.path}</span>
                      <span
                        className="shrink-0"
                        style={{
                          color:
                            statusLabel(receipt.status) === 'failed' ? 'var(--bad)' : 'var(--good)',
                        }}
                      >
                        {statusLabel(receipt.status)}
                      </span>
                    </li>
                  ))}
                </ul>
              </section>
            );
          })}
        </div>
      )}

      <section className="panel glass p-5" aria-label="Quarantine">
        <div className="flex items-center justify-between gap-3">
          <div>
            <h2 className="text-[13px] font-medium">Quarantine</h2>
            <p className="mt-1 text-[12px] text-muted">
              Recently cleaned files, restorable until they expire.
            </p>
          </div>
          {quarantine.length > 0 && (
            <button
              type="button"
              className="btn-ghost"
              disabled={deleting !== null}
              onClick={() => setPurgeOpen(true)}
            >
              <Trash2 size={12} aria-hidden /> Empty quarantine
            </button>
          )}
        </div>

        {/* Permanent-delete progress */}
        {deleting && (
          <div className="mt-3" role="status" aria-live="polite">
            <div className="flex items-center justify-between text-[12px] text-muted">
              <span className="flex items-center gap-2">
                <Trash2 size={12} className="animate-pulse" aria-hidden />
                Deleting… {deleting.done} of {deleting.total}
              </span>
              <span className="numeric">{deletePercent}%</span>
            </div>
            <div className="mt-1.5 h-1 overflow-hidden rounded-full bg-surface-2">
              <div
                className="h-full rounded-full bg-[var(--bad)] transition-[width] duration-200"
                style={{ width: `${deletePercent}%` }}
              />
            </div>
          </div>
        )}

        {quarantine.length === 0 ? (
          <p className="mt-3 text-[14px] text-muted">Nothing in quarantine.</p>
        ) : (
          <div className="mt-3 grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
            {quarantine.slice(0, 60).map((entry) => (
              <article
                key={entry.id}
                className="flex flex-col gap-2 rounded-xl border border-border bg-[rgb(255_255_255_/_0.015)] p-3"
              >
                <div className="flex items-start gap-2">
                  <FileWarning size={13} className="mt-0.5 shrink-0 text-muted" aria-hidden />
                  <p className="min-w-0 break-all font-mono text-[11.5px] leading-snug" title={entry.originalPath}>
                    {entry.originalPath}
                  </p>
                </div>
                <div className="flex items-center justify-between gap-2 border-t border-border/50 pt-2 text-[11px] text-muted">
                  <span className="numeric">
                    {formatBytes(entry.sizeBytes)} · {relativeTime(entry.quarantinedAtMs)}
                  </span>
                  <span className="flex items-center gap-1">
                    <button
                      type="button"
                      className="rounded-md p-1 text-muted transition-colors hover:bg-surface-2 hover:text-text"
                      title="Restore"
                      aria-label={`Restore ${entry.originalPath}`}
                      onClick={() => void restore(entry.id)}
                    >
                      <RotateCcw size={12} />
                    </button>
                    <button
                      type="button"
                      className="rounded-md p-1 text-muted transition-colors hover:bg-surface-2 hover:text-[color:var(--bad)]"
                      title="Delete permanently"
                      aria-label={`Delete ${entry.originalPath} permanently`}
                      disabled={deleting !== null}
                      onClick={() => void deleteEntry(entry)}
                    >
                      <Trash2 size={12} />
                    </button>
                  </span>
                </div>
              </article>
            ))}
          </div>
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
                <p className="text-[13px]">
                  {plan.skipped.length} items skipped (too recent, locked, or not safe to touch).
                </p>
              )}
              <ul className="max-h-40 overflow-auto font-mono text-[13px]">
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
            <ul className="text-[13px]">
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
