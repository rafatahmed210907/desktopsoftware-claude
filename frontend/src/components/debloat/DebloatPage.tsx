import { AlertTriangle, History, LifeBuoy, PackageX, Search, Settings2, Sparkles, Timer, Wrench } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { cn } from '../../lib/cn';
import { springSnappy, staggerChildren } from '../../lib/motion';
import { useUndoCount } from '../../lib/undo';
import { useInsights } from '../../stores/insightsStore';
import { notify } from '../../stores/notificationStore';
import { useUiStore } from '../../stores/uiStore';
import type { DebloatItem, DebloatPlan, DebloatPreset, DebloatReport } from '../../types/maintenance';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';
import { Badge, EmptyState, Skeleton } from '../ui/Display';
import { CategoryCard } from './CategoryCard';
import { APP_ROWS, TWEAK_ROWS, bentoCells } from './layout';
import { statusView, type DebloatStatus } from './status';
import { MASONRY_GRID } from '../../lib/useMasonry';
import { ChangesDialog } from './ChangesDialog';
import { GlassCard } from '../ui/GlassCard';
import { SegmentedControl } from '../ui/SegmentedControl';
import { Switch } from '../ui/Switch';

type Tab = 'all' | 'applied';

const PRESET_ICON: Record<string, typeof Sparkles> = { light: Sparkles, balanced: Settings2, aggressive: Wrench };

function kindBadge(item: DebloatItem) {
  if (item.kind === 'appx') return <Badge tone="bad">Removes app</Badge>;
  if (item.kind === 'scheduledTask') return <Badge tone="neutral">Task</Badge>;
  if (item.category === 'Services') return <Badge tone="neutral">Service</Badge>;
  return null;
}

/**
 * Debloat: pick a preset or individual tweaks, review exactly what changes,
 * optionally make a restore point, then apply. Everything except app
 * removal is backed up and can be reverted per item.
 */
export function DebloatPage() {
  const [items, setItems] = useState<DebloatItem[] | null>(null);
  const [presets, setPresets] = useState<DebloatPreset[]>([]);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [status, setStatus] = useState<DebloatStatus | null>(null);
  const view = useMemo(() => statusView(status), [status]);
  // "Done": in effect, or an app that was removed.
  const applied = useMemo(
    () => new Set([...(status?.active ?? []), ...(status?.removed ?? [])]),
    [status],
  );
  const [preset, setPreset] = useState<string>('custom');
  const [plan, setPlan] = useState<DebloatPlan | null>(null);
  const [query, setQuery] = useState('');
  const [tab, setTab] = useState<Tab>('all');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [elevated, setElevated] = useState(false);
  const [restorePoint, setRestorePoint] = useState(true);
  const [restoreError, setRestoreError] = useState<string | null>(null);
  const [reverting, setReverting] = useState<string | null>(null);
  const [showChanges, setShowChanges] = useState(false);
  const refreshInsights = useInsights((s) => s.refresh);
  const refreshDebloat = useInsights((s) => s.refreshDebloat);

  // A global-search result can pre-fill the filter.
  const pendingSearch = useUiStore((s) => s.pendingSearch);
  const setPendingSearch = useUiStore((s) => s.setPendingSearch);
  useEffect(() => {
    if (pendingSearch !== null) {
      setQuery(pendingSearch);
      setPendingSearch(null);
    }
  }, [pendingSearch, setPendingSearch]);

  // Reads the registry, tasks and installed apps, so it reflects the PC
  // even for changes made outside this app.
  const loadApplied = useCallback(() => {
    invoke<DebloatStatus>('debloat_status')
      // Only a well-formed status: anything else shows no state rather than crashing.
      .then((value) => setStatus(value && Array.isArray(value.active) && Array.isArray(value.revertible) ? value : null))
      .catch(() => {});
  }, []);

  useEffect(() => {
    invoke<DebloatItem[]>('debloat_list')
      .then(setItems)
      .catch((err) => setError(messageOf(err)));
    invoke<DebloatPreset[]>('debloat_presets')
      .then((list) => setPresets(Array.isArray(list) ? list : []))
      .catch(() => {});
    invoke<boolean>('app_is_elevated')
      .then((value) => setElevated(value === true))
      .catch(() => setElevated(false));
  }, []);

  // Again after an undo from a notification.
  const undone = useUndoCount((counts) => counts.debloatRevert);
  useEffect(loadApplied, [loadApplied, undone]);

  const filtered = useMemo(() => {
    const needle = query.toLowerCase();
    return (items ?? []).filter(
      (item) =>
        (tab === 'all' || applied.has(item.id)) &&
        `${item.name} ${item.description} ${item.category}`.toLowerCase().includes(needle),
    );
  }, [items, query, tab, applied]);

  // Tweaks and app removals get separate bento sections: removing an app is
  // the one change Revert can't undo.
  const { tweakCells, appCells } = useMemo(() => {
    const grouped = new Map<string, DebloatItem[]>();
    const appCategories = new Set<string>();
    for (const item of filtered) {
      grouped.set(item.category, [...(grouped.get(item.category) ?? []), item]);
      if (item.kind === 'appx') appCategories.add(item.category);
    }
    return {
      tweakCells: bentoCells(TWEAK_ROWS, grouped, (category) => !appCategories.has(category)),
      appCells: bentoCells(APP_ROWS, grouped, (category) => appCategories.has(category)),
    };
  }, [filtered]);

  const appTotal = items?.filter((item) => item.kind === 'appx').length ?? 0;
  const tweakTotal = (items?.length ?? 0) - appTotal;

  const toggle = (item: DebloatItem) => {
    setPreset('custom');
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(item.id)) {
        next.delete(item.id);
        return next;
      }
      // Alternatives (Alt+Tab shows 3, 5 or 20 tabs): picking one drops the others.
      if (item.choice) (items ?? []).forEach((other) => other.choice === item.choice && next.delete(other.id));
      next.add(item.id);
      return next;
    });
  };

  const toggleCategory = (list: DebloatItem[]) => {
    setPreset('custom');
    setSelected((current) => {
      const next = new Set(current);
      const all = list.every((item) => next.has(item.id));
      list.forEach((item) => (all ? next.delete(item.id) : next.add(item.id)));
      return next;
    });
  };

  const choosePreset = (id: string) => {
    setPreset(id);
    if (id === 'custom') return;
    const chosen = presets.find((item) => item.id === id);
    if (chosen) setSelected(new Set(chosen.itemIds.filter((itemId) => !applied.has(itemId))));
  };

  const preview = async () => {
    setBusy(true);
    setError(null);
    setRestoreError(null);
    try {
      setPlan(await invoke<DebloatPlan>('debloat_plan', { ids: [...selected] }));
    } catch (err) {
      setError(messageOf(err));
    } finally {
      setBusy(false);
    }
  };

  const apply = async (skipRestorePoint = false) => {
    if (!plan) return;
    setBusy(true);
    try {
      if (restorePoint && elevated && !skipRestorePoint) {
        try {
          await invoke('create_restore_point', { description: `Before debloat: ${plan.items.length} tweaks` });
        } catch (err) {
          setRestoreError(messageOf(err));
          return;
        }
      }
      const result = await invoke<DebloatReport>('debloat_apply', { planId: plan.planId });
      const failed = result.receipts.filter((receipt) => !receipt.applied).length;
      if (failed > 0) notify('high', `${failed} change${failed === 1 ? '' : 's'} failed`, 'They are marked in red with the reason.');
      loadApplied();
      setSelected(new Set());
      setPreset('custom');
      setPlan(null);
      // The rest (an app that is gone may have started with Windows) can wait.
      void refreshDebloat().then(refreshInsights);
    } catch (err) {
      setError(messageOf(err));
    } finally {
      setBusy(false);
    }
  };

  const revert = async (item: DebloatItem) => {
    setReverting(item.id);
    try {
      const ok = await invoke<boolean>('debloat_revert', { itemId: item.id });
      if (ok) {
        loadApplied();
        void refreshDebloat();
        notify('low', 'Reverted', `${item.name} is back to how it was.`);
      } else {
        notify('high', 'Nothing to revert', `No saved original value for ${item.name}.`);
      }
    } catch (err) {
      notify('high', 'Revert failed', messageOf(err));
    } finally {
      setReverting(null);
    }
  };

  const planApps = plan?.items.filter((item) => item.kind === 'appx') ?? [];
  const planAdmin = plan?.items.filter((item) => item.privilege === 'elevated') ?? [];
  const count = selected.size;

  return (
    <div className="flex flex-col gap-4 pb-20">
      <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-4">
        {[...presets, { id: 'custom', label: 'Custom', description: 'Pick individual tweaks below. Nothing is selected for you.', itemIds: [] }].map((item) => {
          const Icon = PRESET_ICON[item.id] ?? LifeBuoy;
          const active = preset === item.id;
          const pending = item.itemIds.filter((id) => !applied.has(id)).length;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => choosePreset(item.id)}
              aria-pressed={active}
              className={cn('panel glass relative flex flex-col items-start gap-2 p-4 text-left transition-shadow', active && 'ring-2 ring-[rgb(var(--accent-rgb)/0.55)]')}
            >
              {active && <motion.span layoutId="preset-active" transition={springSnappy} className="absolute inset-0 rounded-[var(--r-lg)]" style={{ background: 'rgb(var(--accent-rgb) / 0.08)' }} aria-hidden />}
              <span className="relative grid h-8 w-8 place-items-center rounded-xl text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.12)' }}>
                <Icon size={16} aria-hidden />
              </span>
              <span className="relative text-[14px] font-semibold text-text">{item.label}</span>
              <span className="relative text-[12px] leading-snug text-muted">{item.description}</span>
              {item.itemIds.length > 0 && (
                <span className="relative mt-auto text-[11.5px] font-medium text-faint">
                  {item.itemIds.length} tweaks · {pending === 0 ? 'all applied' : `${pending} to apply`}
                </span>
              )}
            </button>
          );
        })}
      </div>

      <GlassCard className="gap-3">
        <div className="flex flex-wrap items-center gap-3">
          <SegmentedControl
            label="Show"
            value={tab}
            onChange={setTab}
            options={[
              { value: 'all', label: 'All' },
              { value: 'applied', label: `Applied (${applied.size})` },
            ]}
          />
          <label className="relative min-w-[220px] flex-1">
            <Search size={14} className="absolute left-3 top-1/2 -translate-y-1/2 text-faint" aria-hidden />
            <input className="field w-full pl-9" placeholder="Search tweaks and apps, e.g. Copilot, telemetry, Xbox" value={query} onChange={(event) => setQuery(event.target.value)} aria-label="Search tweaks and apps" />
          </label>
          {items && (
            <Button size="sm" variant="secondary" icon={History} onClick={() => setShowChanges(true)}>
              Show changes{status ? ` (${status.revertible.length + status.removed.length + status.failed.length})` : ''}
            </Button>
          )}
          {items && (
            <p className="tabular text-[12px] text-muted">
              <span className="font-semibold text-text">{tweakTotal}</span> tweaks · <span className="font-semibold text-text">{appTotal}</span> removable apps
            </p>
          )}
        </div>
        {!elevated && (
          <p className="callout callout-warn text-[12px] text-text">Tweaks with a shield change machine-wide settings and need administrator rights; without them they fail safely and nothing changes.</p>
        )}
        {error && (
          <p className="callout callout-bad text-[12.5px]" role="alert">
            {error}
          </p>
        )}
      </GlassCard>

      {items === null ? (
        <GlassCard>
          <Skeleton className="h-48 w-full" />
        </GlassCard>
      ) : tweakCells.length + appCells.length === 0 ? (
        <GlassCard>
          <EmptyState icon={Sparkles} title={tab === 'applied' ? 'No tweaks applied yet' : 'No tweaks match'} description={tab === 'applied' ? 'Pick a preset above to get started.' : 'Try another search.'} />
        </GlassCard>
      ) : (
        <>
          {tweakCells.length > 0 && (
            <motion.div variants={staggerChildren} initial="hidden" animate="show" className={cn(MASONRY_GRID, 'grid-cols-1 md:grid-cols-2 xl:grid-cols-12')}>
              {tweakCells.map((cell) => (
                <CategoryCard key={cell.category} {...cell} noun="tweak" selected={selected}
                  status={view}
                  reverting={reverting}
                  onToggle={toggle}
                  onToggleAll={toggleCategory}
                  onRevert={(item) => void revert(item)} />
              ))}
            </motion.div>
          )}
          {appCells.length > 0 && (
            <section aria-label="Remove apps" className="flex flex-col gap-2.5">
              <div className="mt-2 px-1">
                <h2 className="font-display text-[17px] font-semibold tracking-tight text-text">Remove apps</h2>
                <p className="text-[12px] text-muted">Removed apps don't come back with Revert. Reinstall them from the Microsoft Store if you change your mind.</p>
              </div>
              <motion.div variants={staggerChildren} initial="hidden" animate="show" className={cn(MASONRY_GRID, 'grid-cols-1 md:grid-cols-2 xl:grid-cols-12')}>
                {appCells.map((cell) => (
                  <CategoryCard key={cell.category} {...cell} noun="app" selected={selected}
                    status={view}
                    reverting={reverting}
                    onToggle={toggle}
                    onToggleAll={toggleCategory}
                    onRevert={(item) => void revert(item)} />
                ))}
              </motion.div>
            </section>
          )}
        </>
      )}

      <AnimatePresence>
        <motion.div
          initial={{ y: 40, opacity: 0 }}
          animate={{ y: 0, opacity: 1 }}
          className="glass-raised sticky bottom-3 z-20 mx-auto flex w-full max-w-2xl items-center gap-3 px-4 py-3"
          style={{ borderRadius: 'var(--r-pill)' }}
        >
          <span className="flex-1 text-[12.5px] text-muted">
            <span className="font-semibold text-text">{count}</span> selected
          </span>
          <Button variant="ghost" size="sm" onClick={() => setSelected(new Set())} disabled={count === 0}>
            Clear
          </Button>
          <Button variant="primary" onClick={() => void preview()} disabled={count === 0 || busy} loading={busy && !plan}>
            Review {count} change{count === 1 ? '' : 's'}
          </Button>
        </motion.div>
      </AnimatePresence>

      <ChangesDialog
        open={showChanges}
        onClose={() => setShowChanges(false)}
        status={status}
        items={items ?? []}
        reverting={reverting}
        onRevert={(item) => void revert(item)}
      />

      <Dialog
        open={plan !== null}
        onClose={() => setPlan(null)}
        busy={busy}
        width="lg"
        title={`Apply ${plan?.items.length ?? 0} tweak${plan?.items.length === 1 ? '' : 's'}?`}
        description="Every registry value, service start type and task state is backed up first, so each tweak can be reverted from the Applied tab."
        footer={
          restoreError ? (
            <>
              <Button variant="ghost" onClick={() => setPlan(null)} disabled={busy}>
                Cancel
              </Button>
              <Button variant="primary" loading={busy} onClick={() => void apply(true)}>
                Apply without restore point
              </Button>
            </>
          ) : (
            <>
              <Button variant="ghost" onClick={() => setPlan(null)} disabled={busy}>
                Cancel
              </Button>
              <Button variant={planApps.length > 0 ? 'danger' : 'primary'} loading={busy} onClick={() => void apply()}>
                Apply {plan?.items.length ?? 0}
              </Button>
            </>
          )
        }
      >
        <div className="flex flex-col gap-3">
          <label className="flex items-center justify-between gap-3 rounded-[12px] p-3" style={{ background: 'var(--surface-sunken)' }}>
            <span className="flex items-center gap-2.5">
              <Timer size={16} className="text-accent" aria-hidden />
              <span>
                <span className="block text-[13px] font-semibold text-text">Create a restore point first</span>
                <span className="block text-[11.5px] text-muted">{elevated ? 'A full Windows safety net in addition to per-tweak backups.' : 'Needs administrator rights.'}</span>
              </span>
            </span>
            <Switch label="Create a restore point first" checked={restorePoint && elevated} disabled={!elevated} onChange={() => setRestorePoint((value) => !value)} />
          </label>
          {restoreError && (
            <p className="callout callout-warn text-[12.5px] text-text" role="alert">
              {restoreError}
            </p>
          )}
          {planApps.length > 0 && (
            <p className="callout callout-bad flex gap-2 text-[12.5px] text-text">
              <PackageX size={15} className="mt-0.5 shrink-0 text-bad" aria-hidden />
              {planApps.length} app{planApps.length === 1 ? '' : 's'} will be uninstalled ({planApps.map((item) => item.name).join(', ')}). Reinstall them from the Microsoft Store if you change your mind.
            </p>
          )}
          {planAdmin.length > 0 && !elevated && (
            <p className="callout callout-warn flex gap-2 text-[12.5px] text-text">
              <AlertTriangle size={15} className="mt-0.5 shrink-0 text-warn" aria-hidden />
              {planAdmin.length} tweak{planAdmin.length === 1 ? '' : 's'} need administrator rights and will be skipped.
            </p>
          )}
          <ul className="flex flex-col divide-y divide-[var(--border)] text-[12.5px]">
            {plan?.items.map((item) => (
              <li key={item.id} className="flex items-center justify-between gap-3 py-2">
                <span className="min-w-0 truncate text-text">{item.name}</span>
                <span className="flex shrink-0 items-center gap-1.5 text-[11px] text-muted">
                  {kindBadge(item)}
                  {item.category}
                </span>
              </li>
            ))}
          </ul>
        </div>
      </Dialog>
    </div>
  );
}
