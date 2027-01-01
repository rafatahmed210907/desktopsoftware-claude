import { useWidgetsStore } from '../../stores/widgetsStore';
import type { BarSide, WidgetOptions } from '../../types/widgets';
import { SegmentedControl } from '../ui/SegmentedControl';
import { islandInfo } from './catalog';
import { gathered, together } from './groups';
import { sideOf } from './sides';

const SIDES: { value: BarSide; label: string }[] = [
  { value: 'left', label: 'Left' },
  { value: 'middle', label: 'Middle' },
  { value: 'right', label: 'Right' },
];

/** Where each widget on the bar stands. Those that share a pill go together. */
export function BarSides({ options }: { options: WidgetOptions }) {
  const set = useWidgetsStore((s) => s.set);
  const order = gathered(options.islands, options);
  const one = together(options);
  const choose = (id: string, side: BarSide) => {
    const sides = { ...options.barSides };
    for (const other of order) if (other === id || one(other, id)) sides[other] = side;
    set('barSides', sides);
  };
  return (
    <div>
      <ul aria-label="Where each widget stands">
        {order.map((id) => {
          const { icon: Icon, label } = islandInfo(id);
          return (
            <li key={id} className="flex items-center gap-3 border-b border-[var(--border)] py-2">
              <Icon size={16} className="shrink-0 text-accent" aria-hidden />
              <span className="min-w-0 flex-1 truncate text-[13px] font-medium text-text">{id === 'apps' ? 'Start and apps' : label}</span>
              <SegmentedControl size="sm" label={`Side of ${id === 'apps' ? 'Start and apps' : label}`} options={SIDES} value={sideOf(id, order, options)} onChange={(side) => choose(id, side)} />
            </li>
          );
        })}
      </ul>
      {Object.keys(options.barSides).length > 0 && (
        <button type="button" className="mt-3 text-[12.5px] font-medium text-accent hover:underline" onClick={() => set('barSides', {})}>
          Back to the sides they had
        </button>
      )}
    </div>
  );
}
