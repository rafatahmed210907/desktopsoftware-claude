import { decimal } from '../../lang/say';
import { BatteryMedium, FileText } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import type { ReactNode } from 'react';
import { invoke } from '../../lib/bridge';
import { STORE } from '../../lib/edition';
import { messageOf } from '../../lib/errors';
import { formatBytes } from '../../lib/format';
import { notify } from '../../stores/notificationStore';
import type { BatteryHealth, Hibernation, WakeTask } from '../../types/care';
import { AdminBanner } from '../drivers/AdminBanner';
import { useElevated } from '../drivers/hooks';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { GlassCard } from '../ui/GlassCard';
import { Switch } from '../ui/Switch';

function Line({ title, hint, children }: { title: string; hint?: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-4 py-2">
      <div className="min-w-0">
        <p className="truncate text-[13px] font-medium text-text" title={title}>{title}</p>
        {hint && <p className="text-[12px] text-muted">{hint}</p>}
      </div>
      {children}
    </div>
  );
}

function HibernationCard({ allowed }: { allowed: boolean }) {
  const [state, setState] = useState<Hibernation | null>(null);
  const [busy, setBusy] = useState(false);
  const [asking, setAsking] = useState(false);
  useEffect(() => {
    invoke<Hibernation>('hibernation_get').then(setState).catch(() => {});
  }, []);
  const change = async (command: 'hibernation_set' | 'hibernation_menu', on: boolean) => {
    setAsking(false);
    setBusy(true);
    try {
      setState(await invoke<Hibernation>(command, { on }));
    } catch (error) {
      notify('high', 'Could not change it', messageOf(error));
    } finally {
      setBusy(false);
    }
  };
  if (!state) return null;
  const size = state.fileBytes > 0 ? `Its file (hiberfil.sys) takes ${formatBytes(state.fileBytes)}.` : '';
  return (
    <GlassCard title="Hibernation" subtitle="Saves what is open to the drive and switches the PC off completely.">
      {!state.supported && !state.on ? <p className="text-[12.5px] text-muted">This PC can&apos;t hibernate.</p> : (
        <div className="flex flex-col divide-y divide-[var(--border)]">
          <Line title="Hibernation" hint={`${size} ${state.on ? (state.fastStartup ? 'Fast Startup is on and needs it.' : 'Fast Startup is off.') : 'Off, and Fast Startup with it.'}`.trim()}>
            <Switch label="Hibernation" checked={state.on} disabled={!allowed || busy} onChange={() => (state.on ? setAsking(true) : void change('hibernation_set', true))} />
          </Line>
          <Line title="Show Hibernate in the power menu" hint="In Start, beside Sleep and Shut down.">
            <Switch label="Show Hibernate in the power menu" checked={state.on && state.inMenu} disabled={!allowed || busy || !state.on} onChange={() => void change('hibernation_menu', !state.inMenu)} />
          </Line>
        </div>
      )}
      <ConfirmDialog
        open={asking}
        title="Turn off hibernation?"
        body={`${state.fileBytes > 0 ? `This frees ${formatBytes(state.fileBytes)}. ` : ''}Fast Startup goes off with it, so the PC may start a little slower. A laptop can no longer save your work when its battery runs empty.`}
        confirmLabel="Turn off"
        onCancel={() => setAsking(false)}
        onConfirm={() => void change('hibernation_set', false)}
      />
    </GlassCard>
  );
}

function WakeCard({ allowed }: { allowed: boolean }) {
  const [tasks, setTasks] = useState<WakeTask[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const load = useCallback(() => {
    invoke<WakeTask[]>('wake_tasks').then(setTasks).catch((failure) => setError(messageOf(failure)));
  }, []);
  useEffect(load, [load]);
  const change = async (task: WakeTask) => {
    setBusy(task.path);
    setError(null);
    try {
      await invoke('wake_task_set', { path: task.path, wakes: !task.wakes });
    } catch (failure) {
      setError(`${task.name}: ${messageOf(failure)}`);
    } finally {
      setBusy(null);
      load();
    }
  };
  // What can really wake the PC stands first.
  const sorted = [...(tasks ?? [])].sort((a, b) => Number(b.enabled) - Number(a.enabled));
  return (
    <GlassCard title="Tasks that wake the PC" subtitle="Scheduled tasks that may switch on a sleeping PC. Without that right they run the next time you use it.">
      {error && <p className="callout callout-bad mb-2 text-[12.5px]" role="alert">{error}</p>}
      {tasks === null && !error && <p className="text-[12.5px] text-muted">Looking at the scheduled tasks…</p>}
      {tasks && !tasks.some(({ wakes, enabled }) => wakes && enabled) && <p className="pb-1 text-[12.5px] text-good">No task can wake this PC now.</p>}
      <div className="flex flex-col divide-y divide-[var(--border)]">
        {sorted.map((task) => (
          <Line key={task.path} title={task.name} hint={task.enabled ? task.path.slice(0, -task.name.length) || '\\' : 'Switched off in Windows, so it can\'t wake the PC'}>
            <Switch label={`${task.name} may wake the PC`} checked={task.wakes && task.enabled} disabled={!allowed || busy !== null || !task.enabled} onChange={() => void change(task)} />
          </Line>
        ))}
      </div>
    </GlassCard>
  );
}

const wattHours = (milli: number) => `${decimal(milli / 1000, 1)} Wh`;

function BatteryCard() {
  const [batteries, setBatteries] = useState<BatteryHealth[]>([]);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    invoke<BatteryHealth[]>('battery_health').then((list) => setBatteries(Array.isArray(list) ? list : [])).catch(() => {});
  }, []);
  // A PC without a battery has nothing to say here.
  if (batteries.length === 0) return null;
  const report = async () => {
    setBusy(true);
    try {
      await invoke('file_open', { path: await invoke<string>('battery_report') });
    } catch (error) {
      notify('high', 'Could not make the report', messageOf(error));
    } finally {
      setBusy(false);
    }
  };
  return (
    <GlassCard title="Battery health" subtitle="How much it still holds, compared with when it was new." actions={<Button size="sm" variant="secondary" icon={FileText} loading={busy} onClick={() => void report()}>Full report</Button>}>
      <div className="flex flex-col divide-y divide-[var(--border)]">
        {batteries.map((battery, index) => {
          const left = Math.min(100, Math.round((battery.full / battery.design) * 100));
          return (
            <div key={`${battery.name}-${index}`} className="flex items-center gap-4 py-2">
              <BatteryMedium size={20} className={left >= 80 ? 'shrink-0 text-good' : left >= 60 ? 'shrink-0 text-warn' : 'shrink-0 text-bad'} aria-hidden />
              <div className="min-w-0 flex-1">
                <p className="text-[14px] font-semibold text-text">{left} % <span className="text-[12px] font-normal text-muted">{battery.name}</span></p>
                <p className="text-[12px] text-muted">
                  {wattHours(battery.full)} when full, {wattHours(battery.design)} when new · {battery.cycles === null ? 'charge cycles unknown' : `${battery.cycles} charge cycles`}
                </p>
              </div>
            </div>
          );
        })}
      </div>
    </GlassCard>
  );
}

/** Below the power plans. What needs administrator rights is not in the Store edition. */
export function SleepCards() {
  const elevated = useElevated();
  return (
    <>
      <BatteryCard />
      {!STORE && (
        <>
          {elevated === false && <AdminBanner what="Hibernation and scheduled tasks belong to the whole PC." rest="You can look at them without." />}
          <HibernationCard allowed={elevated === true} />
          <WakeCard allowed={elevated === true} />
        </>
      )}
    </>
  );
}
