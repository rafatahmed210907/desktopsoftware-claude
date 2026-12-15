import { RotateCcw, ShieldCheck, X } from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { useUiStore } from '../../stores/uiStore';
import type { DebloatItem, DebloatPlan, DebloatReport } from '../../types/maintenance';
import { ConfirmDialog } from '../common/ConfirmDialog';

const PREVIEW_LIMIT = 5;

function ItemRow({
  item,
  checked,
  applied,
  onToggle,
  onRevert,
}: {
  item: DebloatItem;
  checked: boolean;
  applied: boolean;
  onToggle: () => void;
  onRevert?: () => void;
}) {
  return (
    <div className="flex items-start gap-3 border-b border-border/40 py-2.5 last:border-b-0">
      <input
        type="checkbox"
        checked={checked}
        onChange={onToggle}
        aria-label={`Select ${item.name}`}
        className="mt-0.5"
      />
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-[13.5px] font-medium">{item.name}</span>
          <span
            className="rounded px-1.5 text-[10px] font-semibold uppercase"
            style={{
              background: item.recommendation === 'safe' ? 'var(--good)' : 'var(--warn)',
              color: '#04120a',
            }}
          >
            {item.recommendation}
          </span>
          {item.privilege === 'elevated' && (
            <span
              className="rounded border px-1.5 text-[10px] uppercase"
              style={{ borderColor: 'var(--warn)', color: 'var(--warn)' }}
              title="Writing these keys needs an elevated process"
            >
              admin
            </span>
          )}
          {item.windows11Only && (
            <span className="rounded border border-border px-1.5 text-[10px] uppercase text-muted">
              Win 11
            </span>
          )}
          {applied && (
            <span
              className="rounded px-1.5 text-[10px] font-semibold uppercase"
              style={{ background: 'var(--accent)', color: 'var(--on-accent)' }}
            >
              applied
            </span>
          )}
        </div>
        <p className="mt-0.5 line-clamp-2 text-[11.5px] text-muted">{item.description}</p>
      </div>
      {applied && onRevert && (
        <button type="button" className="btn-ghost shrink-0" onClick={onRevert}>
          <RotateCcw size={11} aria-hidden /> Undo
        </button>
      )}
    </div>
  );
}

export function DebloatPage() {
  const [items, setItems] = useState<DebloatItem[] | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [applied, setApplied] = useState<Map<string, boolean>>(new Map());
  const [plan, setPlan] = useState<DebloatPlan | null>(null);
  const [report, setReport] = useState<DebloatReport | null>(null);
  const [query, setQuery] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [viewAll, setViewAll] = useState<string | null>(null);

  // A global-search result can pre-fill the filter.
  const pendingSearch = useUiStore((s) => s.pendingSearch);
  const setPendingSearch = useUiStore((s) => s.setPendingSearch);
  useEffect(() => {
    if (pendingSearch !== null) {
      setQuery(pendingSearch);
      setPendingSearch(null);
    }
  }, [pendingSearch, setPendingSearch]);

  const load = useCallback(() => {
    invoke<DebloatItem[]>('debloat_list')
      .then(setItems)
      .catch((err) => setError(String(err)));
  }, []);
  useEffect(load, [load]);

  const filtered = useMemo(
    () =>
      items?.filter((item) =>
        `${item.name} ${item.description} ${item.category}`
          .toLowerCase()
          .includes(query.toLowerCase()),
      ) ?? [],
    [items, query],
  );

  const categories = useMemo(() => {
    const grouped = new Map<string, DebloatItem[]>();
    for (const item of filtered) {
      const list = grouped.get(item.category) ?? [];
      list.push(item);
      grouped.set(item.category, list);
    }
    return [...grouped.entries()];
  }, [filtered]);

  const toggle = (id: string) => {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleCategory = (categoryItems: DebloatItem[]) => {
    setSelected((current) => {
      const next = new Set(current);
      const all = categoryItems.every((item) => next.has(item.id));
      categoryItems.forEach((item) => (all ? next.delete(item.id) : next.add(item.id)));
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

  const viewAllItems = viewAll ? (categories.find(([category]) => category === viewAll)?.[1] ?? []) : [];

  const renderRow = (item: DebloatItem) => (
    <ItemRow
      key={item.id}
      item={item}
      checked={selected.has(item.id)}
      applied={applied.get(item.id) === true}
      onToggle={() => toggle(item.id)}
      onRevert={() => void revert(item)}
    />
  );

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-3">
        <input
          type="search"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder="Search tweaks…"
          aria-label="Search tweaks"
          className="min-w-56 rounded-lg border border-border bg-surface px-3 py-2 text-[14px] outline-none focus-visible:ring-2 focus-visible:ring-accent"
        />
        <span className="flex items-center gap-1.5 text-[12px] text-muted">
          <ShieldCheck size={13} aria-hidden /> Per-user only · original value backed up before
          every change
        </span>
        <button
          type="button"
          className="btn-primary glow-sm ml-auto"
          disabled={busy || selected.size === 0}
          onClick={() => void preview()}
        >
          Review {selected.size} change{selected.size === 1 ? '' : 's'}
        </button>
      </div>

      {error && (
        <div role="alert" className="callout callout-bad text-[14px]">
          {error}
        </div>
      )}

      {items === null && <p className="text-[14px] text-muted">Loading available tweaks…</p>}
      {items?.length === 0 && <p className="text-[14px] text-muted">No tweaks match that search.</p>}

      {/* Category "mother cards": three per row. */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-2 2xl:grid-cols-3">
        {categories.map(([category, categoryItems]) => (
          <section key={category} className="panel glass flex flex-col p-4" aria-label={category}>
            <header className="mb-2 flex items-center justify-between gap-2">
              <h2 className="marker text-[12px] font-medium uppercase tracking-[0.12em] text-muted">
                {category}
                <span className="ml-1.5 text-faint">({categoryItems.length})</span>
              </h2>
              <button
                type="button"
                className="rounded-md border border-border px-2 py-0.5 text-[10.5px] text-muted transition-colors hover:bg-surface-2 hover:text-text"
                onClick={() => toggleCategory(categoryItems)}
              >
                Select all
              </button>
            </header>
            <div className="flex flex-col">
              {categoryItems.slice(0, PREVIEW_LIMIT).map(renderRow)}
            </div>
            {categoryItems.length > PREVIEW_LIMIT && (
              <button
                type="button"
                onClick={() => setViewAll(category)}
                className="mt-2 self-start rounded-md border border-border px-2.5 py-1 text-[11px] text-muted transition-colors hover:border-[var(--border-strong)] hover:text-text"
              >
                View all {categoryItems.length} options
              </button>
            )}
          </section>
        ))}
      </div>

      {/* View-all modal: four cards per row over a blurred backdrop. */}
      {viewAll && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-6 backdrop-blur-md"
          role="presentation"
          onClick={() => setViewAll(null)}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-label={`${viewAll} options`}
            className="panel glass animate-rise-in flex max-h-[85vh] w-full max-w-6xl flex-col overflow-hidden"
            onClick={(event) => event.stopPropagation()}
          >
            <header className="flex items-center justify-between gap-3 border-b border-border px-5 py-3">
              <div>
                <p className="label-caps">Debloat</p>
                <h2 className="text-base font-medium">{viewAll}</h2>
              </div>
              <div className="flex items-center gap-3">
                <button
                  type="button"
                  className="rounded-md border border-border px-2 py-0.5 text-[11px] text-muted hover:bg-surface-2 hover:text-text"
                  onClick={() => toggleCategory(viewAllItems)}
                >
                  Select all
                </button>
                <button
                  type="button"
                  aria-label="Close"
                  className="rounded-md p-1 text-muted hover:bg-surface-2 hover:text-text"
                  onClick={() => setViewAll(null)}
                >
                  <X size={15} />
                </button>
              </div>
            </header>
            <div className="grid grid-cols-1 gap-3 overflow-y-auto p-4 md:grid-cols-2 xl:grid-cols-4">
              {viewAllItems.map((item) => (
                <div
                  key={item.id}
                  className="flex flex-col gap-2 rounded-xl border border-border bg-[rgb(255_255_255_/_0.015)] p-3 transition-colors hover:border-[var(--border-strong)]"
                >
                  <div className="flex items-start gap-2">
                    <input
                      type="checkbox"
                      checked={selected.has(item.id)}
                      onChange={() => toggle(item.id)}
                      aria-label={`Select ${item.name}`}
                      className="mt-0.5"
                    />
                    <div className="min-w-0 flex-1">
                      <p className="text-[13px] font-medium leading-snug">{item.name}</p>
                      <div className="mt-1 flex flex-wrap gap-1">
                        <span
                          className="rounded px-1.5 text-[8.5px] font-semibold uppercase"
                          style={{
                            background:
                              item.recommendation === 'safe' ? 'var(--good)' : 'var(--warn)',
                            color: '#04120a',
                          }}
                        >
                          {item.recommendation}
                        </span>
                        {item.privilege === 'elevated' && (
                          <span
                            className="rounded border px-1.5 text-[8.5px] uppercase"
                            style={{ borderColor: 'var(--warn)', color: 'var(--warn)' }}
                          >
                            admin
                          </span>
                        )}
                        {applied.get(item.id) && (
                          <span
                            className="rounded px-1.5 text-[8.5px] font-semibold uppercase"
                            style={{ background: 'var(--accent)', color: 'var(--on-accent)' }}
                          >
                            applied
                          </span>
                        )}
                      </div>
                    </div>
                  </div>
                  <p className="line-clamp-3 text-[11.5px] leading-relaxed text-muted">
                    {item.description}
                  </p>
                  {applied.get(item.id) && (
                    <button
                      type="button"
                      className="btn-ghost mt-auto self-start"
                      onClick={() => void revert(item)}
                    >
                      <RotateCcw size={11} aria-hidden /> Undo
                    </button>
                  )}
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {report && (
        <section className="panel glass p-5" aria-label="Apply result">
          <h2 className="text-[14px] font-semibold">
            Applied {report.appliedCount} of {report.receipts.length} changes
          </h2>
          <ul className="mt-2 text-[13px] text-muted">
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
        onConfirm={() => void apply()}
        body={
          plan && (
            <div className="flex flex-col gap-2">
              <p>These per-user settings will change. Each original value is saved first.</p>
              <ul className="max-h-52 overflow-auto text-[13px]">
                {plan.changes.map((change, index) => (
                  <li
                    key={`${change.itemId}-${change.key}-${change.valueName}-${index}`}
                    className="border-b border-border/40 py-1"
                  >
                    <span className="font-medium">{plan.items[index]?.name}</span>
                    <span className="block break-all font-mono text-muted">
                      {change.value === 'deleteKey'
                        ? `${change.key} → remove whole key`
                        : `${change.key} → ${change.valueName || '(default)'} = ${change.value}`}
                    </span>
                  </li>
                ))}
              </ul>
              <p className="text-[13px] text-muted">Explorer may need a restart for some changes to show.</p>
            </div>
          )
        }
      />
    </div>
  );
}
