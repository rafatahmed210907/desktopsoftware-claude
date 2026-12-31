import { Accessibility, ArrowDown, ArrowUp, Bell, Bluetooth, Camera, Contrast, Gauge, Keyboard, Maximize2, Monitor, Moon, Pipette, Target, Volume2, Wifi } from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { IconButton } from '../ui/Button';
import { Switch } from '../ui/Switch';
import { enlarged, LARGE, swapped, TILE_LABELS, tileOrder } from './tiles';

const ICONS: Record<string, LucideIcon> = {
  wifi: Wifi, bluetooth: Bluetooth, sound: Volume2, power: Gauge, quiet: Bell, focus: Target, theme: Contrast, screenshot: Camera,
  picker: Pipette, 'night-light': Moon, displays: Monitor, accessibility: Accessibility, keyboard: Keyboard,
};

/** The tiles of quick settings: which ones, in which order, and which of them are large. */
export function QuickTiles({ options }: { options: WidgetOptions }) {
  const set = useWidgetsStore((s) => s.set);
  const order = tileOrder(options.quickTiles);
  const off = options.quickTilesOff;
  return (
    <ul className="flex flex-col divide-y divide-[var(--border)]" aria-label="Tiles of quick settings">
      {order.map((id, index) => {
        const label = TILE_LABELS[id]!;
        const Icon = ICONS[id]!;
        const on = !off.includes(id);
        return (
          <li key={id} className="flex items-center gap-3 py-2">
            <Icon size={16} className={on ? 'shrink-0 text-accent' : 'shrink-0 text-faint'} aria-hidden />
            <span className="min-w-0 flex-1 text-[13px] font-medium text-text">{label}</span>
            {index < LARGE
              ? <span className="text-[11.5px] font-medium text-accent">Large</span>
              : <IconButton icon={Maximize2} label={`Make ${label} large`} size={14} disabled={!on} onClick={() => set('quickTiles', enlarged(order, off, id))} />}
            <span className="flex">
              <IconButton icon={ArrowUp} label={`Move ${label} up`} size={14} disabled={index === 0} onClick={() => set('quickTiles', swapped(order, index, index - 1))} />
              <IconButton icon={ArrowDown} label={`Move ${label} down`} size={14} disabled={index === order.length - 1} onClick={() => set('quickTiles', swapped(order, index, index + 1))} />
            </span>
            <Switch label={`Show ${label}`} checked={on} onChange={() => set('quickTilesOff', on ? [...off, id] : off.filter((other) => other !== id))} />
          </li>
        );
      })}
    </ul>
  );
}
