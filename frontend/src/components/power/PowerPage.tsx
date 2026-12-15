import { useCallback, useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';

interface PowerPlan {
  guid: string;
  name: string;
  active: boolean;
}

export function PowerPage() {
  const [plans, setPlans] = useState<PowerPlan[] | null>(null);
  const [pinned, setPinned] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  const load = useCallback(() => {
    invoke<PowerPlan[]>('power_plans_list')
      .then(setPlans)
      .catch((err) => setError(String(err)));
    invoke<string | null>('power_plan_pinned')
      .then(setPinned)
      .catch(() => {});
  }, []);

  useEffect(load, [load]);

  const activate = async (guid: string) => {
    setBusy(guid);
    setError(null);
    try {
      await invoke('power_plan_set', { guid });
      load();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(null);
    }
  };

  const unpin = async () => {
    try {
      await invoke('power_plan_pin', { guid: null });
      load();
    } catch (err) {
      setError(String(err));
    }
  };

  const addUltimate = async () => {
    try {
      await invoke('power_plan_add_ultimate');
      load();
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <div className="flex max-w-3xl flex-col gap-4">
      <p className="text-[12px] text-muted">
        Pick a plan and it stays active: a watchdog re-applies it whenever Windows (or another
        tool) switches it behind your back.
      </p>
      {error && (
        <div role="alert" className="callout callout-bad text-sm">
          {error}
        </div>
      )}

      <section className="panel glass flex flex-col p-2" aria-label="Power plans">
        {plans === null && <p className="p-3 text-sm text-muted">Reading power plans…</p>}
        {(plans ?? []).map((plan) => (
          <div
            key={plan.guid}
            className="flex items-center justify-between gap-3 rounded-lg px-3 py-2.5 transition-colors hover:bg-surface-2"
          >
            <div className="flex min-w-0 items-center gap-3">
              <span
                className={`h-2 w-2 shrink-0 ${plan.active ? 'glow-dot' : ''}`}
                style={{ background: plan.active ? 'var(--accent)' : 'var(--faint)' }}
                aria-hidden
              />
              <div className="min-w-0">
                <p className="truncate text-[12.5px]">{plan.name}</p>
                <p className="truncate font-mono text-[9.5px] text-faint">{plan.guid}</p>
              </div>
            </div>
            <div className="flex shrink-0 items-center gap-2">
              {pinned === plan.guid && (
                <span className="status-pill" style={{ color: 'var(--good)' }}>
                  pinned
                </span>
              )}
              {plan.active ? (
                <span className="status-pill" style={{ color: 'var(--accent)' }}>
                  active
                </span>
              ) : (
                <button
                  type="button"
                  className="btn-ghost"
                  disabled={busy !== null}
                  onClick={() => void activate(plan.guid)}
                >
                  {busy === plan.guid ? 'Activating…' : 'Activate'}
                </button>
              )}
            </div>
          </div>
        ))}
      </section>

      <div className="flex flex-wrap items-center gap-3">
        <button type="button" className="btn-ghost" onClick={() => void addUltimate()}>
          Add Ultimate Performance
        </button>
        {pinned && (
          <button type="button" className="btn-ghost" onClick={() => void unpin()}>
            Stop keeping a plan active
          </button>
        )}
      </div>
    </div>
  );
}
