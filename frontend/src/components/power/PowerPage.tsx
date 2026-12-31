import { locale } from '../../lang/say';
import { Pin, PinOff, Plus, RotateCcw, Trash2, Zap } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { cachedInvoke, invalidate } from '../../lib/cache';
import { cn } from '../../lib/cn';
import { useInsights } from '../../stores/insightsStore';
import type { PowerPlan } from '../../stores/insightsStore';
import { notify } from '../../stores/notificationStore';
import { Button, IconButton } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { GlassCard } from '../ui/GlassCard';
import { NewSpot } from '../ui/NewMark';
import { SleepCards } from './SleepCards';

interface RemovedPlan {
  guid: string;
  name: string;
  removedAtMs: number;
}

/** Windows falls back to Balanced, so the backend refuses to remove it. */
const BALANCED_GUID = '381b4222-f694-41f0-9685-ff5bb260df2e';

const removedWhen = (ms: number) => new Date(ms).toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' });

export function PowerPage() {
  const [plans, setPlans] = useState<PowerPlan[] | null>(null);
  const [removed, setRemoved] = useState<RemovedPlan[]>([]);
  const [pinned, setPinned] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<PowerPlan | null>(null);

  const load = useCallback(() => {
    cachedInvoke<PowerPlan[]>('power_plans_list', undefined, 10_000)
      .then((list) => {
        setPlans(list);
        useInsights.getState().setPowerPlans(list);
      })
      .catch((err) => setError(messageOf(err)));
    invoke<string | null>('power_plan_pinned')
      .then(setPinned)
      .catch(() => {});
    invoke<RemovedPlan[]>('power_plans_removed')
      .then((list) => setRemoved(Array.isArray(list) ? list : []))
      .catch(() => {});
  }, []);

  useEffect(load, [load]);

  const refresh = () => {
    invalidate('power_plans_list');
    load();
  };

  // Several plans can share a name (two "Ultimate Performance" copies); number them.
  const labels = new Map<string, string>();
  const total = new Map<string, number>();
  (plans ?? []).forEach((plan) => total.set(plan.name, (total.get(plan.name) ?? 0) + 1));
  const nth = new Map<string, number>();
  (plans ?? []).forEach((plan) => {
    const count = (nth.get(plan.name) ?? 0) + 1;
    nth.set(plan.name, count);
    labels.set(plan.guid, (total.get(plan.name) ?? 0) > 1 ? `${plan.name} (${count})` : plan.name);
  });
  const label = (plan: PowerPlan) => labels.get(plan.guid) ?? plan.name;

  const run = async (key: string, action: () => Promise<unknown>, success: [string, string], failure: string) => {
    setBusy(key);
    setError(null);
    try {
      await action();
      notify('low', ...success);
      refresh();
    } catch (err) {
      setError(messageOf(err));
      notify('high', failure, messageOf(err));
    } finally {
      setBusy(null);
    }
  };

  const activate = (plan: PowerPlan) =>
    run(plan.guid, () => invoke('power_plan_set', { guid: plan.guid }), ['Power plan activated', `${plan.name} is now kept active.`], 'Could not change the power plan');

  const remove = async (plan: PowerPlan) => {
    await run(
      plan.guid,
      () => invoke('power_plan_remove', { guid: plan.guid, name: plan.name }),
      ['Power plan removed', `${plan.name} was backed up. Restore it any time below.`],
      'Could not remove the power plan',
    );
    setConfirm(null);
  };

  const restore = (plan: RemovedPlan) =>
    run(plan.guid, () => invoke('power_plan_restore', { guid: plan.guid }), ['Power plan restored', `${plan.name} is back in the list.`], 'Could not restore the power plan');

  return (
    <div className="flex max-w-3xl flex-col gap-4">
      <p className="text-[13px] text-muted">
        Pick a plan and it stays active: a watchdog re-applies it whenever Windows (or another tool) switches it behind your back. Removed plans are backed up first, so you can bring them back.
      </p>
      {error && (
        <div role="alert" className="callout callout-bad text-[13px]">
          {error}
        </div>
      )}

      <GlassCard padded={false} aria-label="Power plans" className="p-2">
        {plans === null && <p className="p-3 text-[13px] text-muted">Reading power plans…</p>}
        <ul className="flex flex-col">
          {(plans ?? []).map((plan) => {
            const protectedPlan = plan.guid === BALANCED_GUID;
            return (
              <li key={plan.guid} className={cn('flex items-center justify-between gap-3 rounded-[12px] px-3 py-2.5 transition-colors', plan.active ? 'bg-[rgb(var(--accent-rgb)/0.08)]' : 'hover:bg-[var(--hover)]')}>
                <div className="flex min-w-0 items-center gap-3">
                  <span className={cn('grid h-8 w-8 shrink-0 place-items-center rounded-[10px]', plan.active ? 'text-accent' : 'text-faint')} style={{ background: plan.active ? 'rgb(var(--accent-rgb) / 0.14)' : 'var(--surface-sunken)' }}>
                    <Zap size={15} aria-hidden />
                  </span>
                  <div className="min-w-0">
                    <p className="truncate text-[13.5px] font-medium text-text">{label(plan)}</p>
                    <p className="truncate font-mono text-[10.5px] text-faint">{plan.guid}</p>
                  </div>
                </div>
                <div className="flex shrink-0 items-center gap-1.5">
                  {pinned === plan.guid && (
                    <span className="status-pill" style={{ color: 'var(--good)' }}>
                      <Pin size={11} aria-hidden /> pinned
                    </span>
                  )}
                  {plan.active ? (
                    <span className="status-pill" style={{ color: 'var(--accent)' }}>
                      active
                    </span>
                  ) : (
                    <Button size="sm" variant="secondary" disabled={busy !== null} loading={busy === plan.guid && confirm === null} onClick={() => void activate(plan)}>
                      Activate
                    </Button>
                  )}
                  <IconButton
                    icon={Trash2}
                    size={15}
                    label={protectedPlan ? 'Balanced is the plan Windows falls back to, so it stays' : plan.active ? 'Switch to another plan before removing this one' : `Remove ${label(plan)}`}
                    disabled={busy !== null || plan.active || protectedPlan}
                    onClick={() => setConfirm(plan)}
                    className="hover:text-bad disabled:opacity-30"
                  />
                </div>
              </li>
            );
          })}
        </ul>
      </GlassCard>

      <div className="flex flex-wrap items-center gap-2">
        <Button variant="secondary" icon={Plus} disabled={busy !== null} onClick={() => void run('ultimate', () => invoke('power_plan_add_ultimate'), ['Ultimate Performance added', 'It now appears in the plan list.'], 'Could not add Ultimate Performance')}>
          Add Ultimate Performance
        </Button>
        {pinned && (
          <Button variant="ghost" icon={PinOff} onClick={() => void run('unpin', () => invoke('power_plan_pin', { guid: null }), ['Power plan no longer pinned', 'Windows can switch plans again.'], 'Could not unpin')}>
            Stop keeping a plan active
          </Button>
        )}
      </div>

      {removed.length > 0 && (
        <GlassCard title="Removed plans" subtitle="Backed up when you removed them. Restore brings a plan back exactly as it was." className="gap-1">
          <ul className="flex flex-col">
            {removed.map((plan) => (
              <li key={plan.guid} className="flex items-center justify-between gap-3 rounded-[12px] px-1 py-2">
                <div className="min-w-0">
                  <p className="truncate text-[13px] font-medium text-text">{plan.name}</p>
                  <p className="truncate text-[11px] text-faint">Removed {removedWhen(plan.removedAtMs)}</p>
                </div>
                <Button size="sm" variant="secondary" icon={RotateCcw} disabled={busy !== null} loading={busy === plan.guid} onClick={() => void restore(plan)}>
                  Restore
                </Button>
              </li>
            ))}
          </ul>
        </GlassCard>
      )}

      <NewSpot id="sleep" className="flex flex-col gap-4">
        <SleepCards />
      </NewSpot>

      <ConfirmDialog
        open={confirm !== null}
        title={`Remove ${confirm ? label(confirm) : 'this plan'}?`}
        body="Windows stops listing this plan. It's exported to a backup first, so you can restore it from Removed plans."
        confirmLabel="Remove plan"
        tone="danger"
        busy={confirm !== null && busy === confirm.guid}
        onConfirm={() => confirm && void remove(confirm)}
        onCancel={() => setConfirm(null)}
      />
    </div>
  );
}
