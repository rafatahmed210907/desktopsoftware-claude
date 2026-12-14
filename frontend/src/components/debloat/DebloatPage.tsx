import { RotateCcw, ShieldCheck } from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { invoke } from '../../lib/bridge';
import type { DebloatItem, DebloatPlan, DebloatReport } from '../../types/maintenance';
import { ConfirmDialog } from '../common/ConfirmDialog';

/**
 * Conservative customization screen. Nothing is selected by default and every
 * item shows what it changes and how to undo it. Applies only after an explicit
 * plan preview and confirmation.
 */
export function DebloatPage() {
  const [items, setItems] = useState<DebloatItem[] | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [applied, setApplied] = useState<Map<string, boolean>>(new Map());
  const [plan, setPlan] = useState<DebloatPlan | null>(null);
  const [report, setReport] = useState<DebloatReport | null>(null);
  const [query, setQuery] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    invoke<DebloatItem[]>('debloat_list').then(setItems).catch((err) => setError(String(err)));
  }, []);
  useEffect(load, [load]);

  const filtered = useMemo(
    () =>
      items?.filter((item) =>
        `${item.name} ${item.description} ${item.category}`.toLowerCase().includes(query.toLowerCase()),
      ) ?? [],
    [items, query],
  );
  const categories = useMemo(() => [...new Set(filtered.map((item) => item.category))], [filtered]);

  const toggle = (id: string) => {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleCategory = (category: string) => {
    const ids = filtered.filter((item) => item.category === category).map((item) => item.id);
    setSelected((current) => {
      const next = new Set(current);
      const all = ids.length > 0 && ids.every((id) => next.has(id));
      ids.forEach((id) => (all ? next.delete(id) : next.add(id)));
      return next;
    });
  };

  const preview = async () => {
    setBusy(true);
    setError(null);
    try {
      setPlan(await invoke<DebloatPlan>('debloat_plan', { ids: [...selected] }));
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const apply = async () => {
    if (!plan) return;
    setBusy(true);
    try {
      const result = await invoke<DebloatReport>('debloat_apply', { planId: plan.planId });
      setReport(result);
      const next = new Map(applied);
      result.receipts.forEach((receipt) => next.set(receipt.itemId, receipt.applied));
      setApplied(next);
      setSelected(new Set());
      setPlan(null);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const revert = async (item: DebloatItem) => {
    try {
      const ok = await invoke<boolean>('debloat_revert', { itemId: item.id });
      setApplied((current) => {
        const next = new Map(current);
        next.set(item.id, !ok);
        return next;
      });
      if (!ok) setError(`No saved original value for ${item.name}.`);
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-3">
        <input
          type="search"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder="Search tweaks…"
          aria-label="Search tweaks"
          className="min-w-56 rounded-lg border border-border bg-surface px-3 py-2 text-sm focus-visible:ring-2 focus-visible:ring-accent"
        />
        <span className="flex items-center gap-1.5 text-xs text-muted">
          <ShieldCheck size={14} aria-hidden /> Per-user only · original value backed up before every change
        </span>
        <button
          type="button"
          className="ml-auto rounded-lg px-4 py-2 text-sm font-medium text-[color:var(--on-accent)] disabled:opacity-60"
          style={{ background: 'var(--accent)' }}
          disabled={busy || selected.size === 0}
          onClick={preview}
        >
          Review {selected.size} change{selected.size === 1 ? '' : 's'}
        </button>
      </div>

      {error && (
        <div role="alert" className="panel border p-4 text-sm" style={{ borderColor: 'var(--bad)' }}>
          {error}
        </div>
      )}

      {items === null && <p className="text-sm text-muted">Loading available tweaks…</p>}
      {items?.length === 0 && <p className="text-sm text-muted">No tweaks match that search.</p>}

      {categories.map((category) => (
        <section key={category} className="panel glass p-5" aria-label={category}>
          <h2 className="mb-3 flex items-center justify-between text-sm font-semibold text-muted">
            <span>
              {category}{' '}
              <span className="text-faint">
                ({filtered.filter((item) => item.category === category).length})
              </span>
            </span>
            <button
              type="button"
              className="rounded-md border border-border px-2 py-0.5 text-[10px] font-normal text-muted transition-colors hover:bg-surface-2 hover:text-text"
              onClick={() => toggleCategory(category)}
            >
              Select all
            </button>
          </h2>
          <div className="flex flex-col divide-y divide-border/40">
            {filtered
              .filter((item) => item.category === category)
              .map((item) => (
                <div key={item.id} className="flex items-start gap-3 py-3 first:pt-0 last:pb-0">
                  <input
                    type="checkbox"
                    checked={selected.has(item.id)}
                    onChange={() => toggle(item.id)}
                    aria-label={`Select ${item.name}`}
                    className="mt-0.5 h-4 w-4 accent-[var(--accent)]"
                  />
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-sm font-medium">{item.name}</span>
                      <span
                        className="rounded px-1.5 text-[10px]"
                        style={{
                          background:
                            item.recommendation === 'safe' ? 'var(--good)' : 'var(--warn)',
                          color: '#000',
                        }}
                      >
                        {item.recommendation}
                      </span>
                      {item.windows11Only && (
                        <span className="rounded border border-border px-1.5 text-[10px] text-muted">
                          Win 11
                        </span>
                      )}
                      {item.privilege === 'elevated' && (
                        <span
                          className="rounded border px-1.5 text-[10px]"
                          style={{ borderColor: 'var(--warn)', color: 'var(--warn)' }}
                          title="Writing these keys needs an elevated process"
                        >
                          admin
                        </span>
                      )}
                      {applied.get(item.id) && (
                        <span className="rounded px-1.5 text-[10px]" style={{ background: 'var(--accent)', color: '#000' }}>
                          applied
                        </span>
                      )}
                    </div>
                    <p className="mt-1 text-xs text-muted">{item.description}</p>
                  </div>
                  {applied.get(item.id) && (
                    <button
                      type="button"
                      className="flex shrink-0 items-center gap-1 rounded-lg border border-border px-2.5 py-1 text-xs hover:bg-surface-2"
                      onClick={() => revert(item)}
                    >
                      <RotateCcw size={12} aria-hidden /> Undo
                    </button>
                  )}
                </div>
              ))}
          </div>
        </section>
      ))}

      {report && (
        <section className="panel glass p-5" aria-label="Apply result">
          <h2 className="text-sm font-semibold">
            Applied {report.appliedCount} of {report.receipts.length} changes
          </h2>
          <ul className="mt-2 text-xs text-muted">
            {report.receipts.map((receipt) => (
              <li key={receipt.itemId}>
                {receipt.itemId}: {receipt.detail}
              </li>
            ))}
          </ul>
        </section>
      )}

      <ConfirmDialog
        open={plan !== null}
        title="Review and apply changes"
        tone="default"
        confirmLabel={`Apply ${plan?.items.length ?? 0} changes`}
        busy={busy}
        onCancel={() => setPlan(null)}
        onConfirm={apply}
        body={
          plan && (
            <div className="flex flex-col gap-2">
              <p>These per-user settings will change. Each original value is saved first.</p>
              <ul className="max-h-52 overflow-auto text-xs">
                {plan.changes.map((change, index) => (
                  <li key={`${change.key}-${change.valueName}`} className="border-b border-border/40 py-1">
                    <span className="font-medium">{plan.items[index]?.name}</span>
                    <span className="block break-all font-mono text-muted">
                      {change.value === 'deleteKey'
                        ? `${change.key} → remove whole key`
                        : `${change.key} → ${change.valueName || '(default)'} = ${change.value}`}
                    </span>
                  </li>
                ))}
              </ul>
              <p className="text-xs text-muted">Explorer may need a restart for some changes to show.</p>
            </div>
          )
        }
      />
    </div>
  );
}
