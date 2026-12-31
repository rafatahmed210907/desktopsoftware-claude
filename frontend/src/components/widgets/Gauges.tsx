import { ArrowLeft, ArrowRight, Cpu, HardDrive, MemoryStick, Monitor } from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { IconButton } from '../ui/Button';
import { Switch } from '../ui/Switch';
import { switchedOn, useSteadyOrder } from './steadyOrder';

const GAUGES: { id: string; label: string; icon: LucideIcon }[] = [
  { id: 'cpu', label: 'Processor', icon: Cpu },
  { id: 'memory', label: 'Memory', icon: MemoryStick },
  { id: 'disk', label: 'Disk', icon: HardDrive },
  { id: 'gpu', label: 'Graphics card', icon: Monitor },
];

/** The bars of the task manager widget: which ones, and in which order. One of them always stays. */
export function Gauges({ options }: { options: WidgetOptions }) {
  const set = useWidgetsStore((s) => s.set);
  const shown = options.gauges.filter((id) => GAUGES.some((gauge) => gauge.id === id));
  const all = useSteadyOrder('widgets-gauge-rows', shown, GAUGES.map((gauge) => gauge.id));
  const move = (index: number, by: number) => {
    const next = [...shown];
    [next[index], next[index + by]] = [next[index + by]!, next[index]!];
    set('gauges', next);
  };
  return (
    <ul className="flex flex-col divide-y divide-[var(--border)]" aria-label="Bars of the task manager">
      {all.map((id) => {
        const { label, icon: Icon } = GAUGES.find((gauge) => gauge.id === id)!;
        const index = shown.indexOf(id);
        const on = index >= 0;
        return (
          <li key={id} className="flex items-center gap-3 py-2">
            <Icon size={16} className={on ? 'shrink-0 text-accent' : 'shrink-0 text-faint'} aria-hidden />
            <span className="min-w-0 flex-1 text-[13px] font-medium text-text">{label}</span>
            {on && (
              <span className="flex">
                <IconButton icon={ArrowLeft} label={`Move ${label} left`} size={14} disabled={index === 0} onClick={() => move(index, -1)} />
                <IconButton icon={ArrowRight} label={`Move ${label} right`} size={14} disabled={index === shown.length - 1} onClick={() => move(index, 1)} />
              </span>
            )}
            <Switch label={`Show ${label}`} checked={on} disabled={on && shown.length === 1} onChange={() => set('gauges', on ? shown.filter((other) => other !== id) : switchedOn(all, shown, id))} />
          </li>
        );
      })}
    </ul>
  );
}
