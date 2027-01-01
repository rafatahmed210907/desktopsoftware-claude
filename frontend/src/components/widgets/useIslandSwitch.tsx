import { useState } from 'react';
import type { ReactNode } from 'react';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { BAR_PARTS, islandInfo, isShown, toggleIsland } from './catalog';
import { barFit, smaller } from './fit';
import type { Fit } from './fit';
import { gathered } from './groups';

/**
 * Switches a widget on the bar, and asks first when there is no room for it. `dialog` has to be shown.
 * `switchOn`: the widgets with this one, where its place is not the usual one.
 */
export function useIslandSwitch(options: WidgetOptions, switchOn: (id: string) => string[] = (id) => toggleIsland(options.islands, id)): { change: (id: string) => void; now: Fit; dialog: ReactNode } {
  const order = options.islands;
  const apply = useWidgetsStore((s) => s.apply);
  const tray = useWidgetsStore((s) => s.status?.trayIcons ?? 0);
  /** Switched on, but there is no room for it yet. */
  const [asking, setAsking] = useState<string | null>(null);
  const toggled = (id: string) => gathered(order.includes(id) ? toggleIsland(order, id) : switchOn(id), options);
  const fit = (islands: string[]) => barFit(islands.filter((id) => !BAR_PARTS.some(({ island }) => island === id) || isShown(id, options)), tray, options, window.screen.width);
  const now = fit(order);
  const next = fit(asking ? toggled(asking) : order);
  const change = (id: string) => {
    const islands = toggled(id);
    const size = options.shrink ? now.size : 1;
    if (!order.includes(id) && (fit(islands).size < size || fit(islands).full)) setAsking(id);
    else apply({ islands });
  };
  const name = asking ? islandInfo(asking).label : '';
  const dialog = (
    <ConfirmDialog
      open={asking !== null}
      title={`No room for ${name}`}
      confirmLabel={next.full ? 'Turn on anyway' : 'Make everything smaller'}
      cancelLabel="Leave it off"
      onCancel={() => setAsking(null)}
      onConfirm={() => {
        if (asking) apply({ islands: toggled(asking), shrink: true });
        setAsking(null);
      }}
      body={
        next.full
          ? `The bar is full. Even at the smallest size there isn’t room for ${name} on this screen, so something at the end of the bar would be left out.`
          : `With ${name} the bar is wider than this screen. To fit it, the widgets on the bar get ${smaller(next.size)} smaller than normal. What opens from them keeps its size. They grow back when you switch something off.`
      }
    />
  );
  return { change, now, dialog };
}
