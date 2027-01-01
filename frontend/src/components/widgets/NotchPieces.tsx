import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { Switch } from '../ui/Switch';
import { NOTCH_PIECES } from './catalog';

export function NotchPieces({ options }: { options: WidgetOptions }) {
  const apply = useWidgetsStore((s) => s.apply);
  const off = options.notchWithout;
  const toggle = (id: string) => apply({ notchWithout: NOTCH_PIECES.map((piece) => piece.id).filter((other) => (other === id ? !off.includes(id) : off.includes(other))) });
  return (
    <ul className="grid gap-x-8 sm:grid-cols-2" aria-label="Parts of the motion island">
      {NOTCH_PIECES.map(({ id, label, hint }) => (
        <li key={id} className="flex items-center gap-3 border-t border-border py-2">
          <div className="min-w-0 flex-1">
            <p className="text-[13px] font-medium text-text">{label}</p>
            <p className="text-[11.5px] leading-snug text-muted">{hint}</p>
          </div>
          <Switch label={label} checked={!off.includes(id)} onChange={() => toggle(id)} />
        </li>
      ))}
    </ul>
  );
}
