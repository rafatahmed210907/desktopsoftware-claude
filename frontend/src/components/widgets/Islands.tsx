import { ArrowLeft, ArrowRight, Lock, SlidersHorizontal } from 'lucide-react';
import { motion } from 'motion/react';
import type { ReactNode } from 'react';
import { HIGHLIGHTS } from '../../data/highlights';
import { springSoft } from '../../lib/motion';
import { useBarEditor } from '../../stores/barEditor';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { Button, IconButton } from '../ui/Button';
import { NewSpot } from '../ui/NewMark';
import { Switch } from '../ui/Switch';
import { BAR_PARTS, ISLANDS, islandInfo, isShown } from './catalog';
import { cn } from '../../lib/cn';
import { smaller } from './fit';
import { gathered, moveInBar } from './groups';
import { switchedOn, useSteadyOrder } from './steadyOrder';
import { useIslandSwitch } from './useIslandSwitch';
import { Note } from './WidgetsFrame';

function Item({ id, on, children }: { id: string; on: boolean; children: ReactNode }) {
  const { icon: Icon, label, hint } = islandInfo(id);
  const fresh = HIGHLIGHTS.find((item) => item.view === 'widgetBar' && item.id === id)?.id;
  return (
    <motion.li layout transition={springSoft} className="border-b border-[var(--border)]">
      <NewSpot id={fresh}>
        <div className="flex items-center gap-3 py-2">
          <Icon size={17} className={on ? 'shrink-0 text-accent' : 'shrink-0 text-faint'} aria-hidden />
          <div className="min-w-0 flex-1">
            <p className={on ? 'text-[13px] font-medium text-text' : 'text-[13px] font-medium text-muted'}>{label}</p>
            <p className="truncate text-[11.5px] text-muted" title={hint}>{hint}</p>
          </div>
          {children}
        </div>
      </NewSpot>
    </motion.li>
  );
}

const LIST = 'grid grid-cols-1 gap-x-10 xl:grid-cols-2';

/** Every widget in its place, from left to right, whether it is on the bar or not. */
export function Islands({ options }: { options: WidgetOptions }) {
  const order = gathered(options.islands, options);
  const set = useWidgetsStore((s) => s.set);
  const chosen = useBarEditor((s) => s.chosen);
  const choose = useBarEditor((s) => s.choose);
  const rows = useSteadyOrder('widgets-bar-rows', order, ISLANDS.map(({ id }) => id), 'show-desktop');
  const { change, now, dialog } = useIslandSwitch(options, (id) => switchedOn(rows, order, id));
  return (
    <div>
      {now.size < 1 && !options.shrink && (
        <div className="mb-3">
          <Note tone="warn">
            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
              <span className="min-w-[200px] flex-1">The bar is too full for this screen, so some widgets or app icons are left out.</span>
              <Button size="sm" variant="secondary" onClick={() => set('shrink', true)}>Make it fit</Button>
            </div>
          </Note>
        </div>
      )}
      {now.size < 1 && options.shrink && (
        <p className="mb-2 text-[12px] text-muted">
          {now.full ? 'Even at the smallest size not everything fits. Switch something off to see all of it.' : `The widgets on the bar are ${smaller(now.size)} smaller, so that all of them fit.`}
        </p>
      )}
      <ol className={LIST} aria-label="Widgets on the bar">
        {rows.map((id) => {
          const { label, fixed } = islandInfo(id);
          const index = order.indexOf(id);
          const there = index >= 0;
          const [left, right] = there ? [moveInBar(order, index, -1, options), moveInBar(order, index, 1, options)] : [order, order];
          return (
            <Item key={id} id={id} on={there && isShown(id, options)}>
              <span className="flex">
                <IconButton icon={SlidersHorizontal} label={`Change the look of ${label}`} size={14} active={chosen === id} disabled={!there} onClick={() => choose(id)} />
                <IconButton icon={ArrowLeft} label={`Move ${label} left`} size={14} disabled={left === order} onClick={() => set('islands', left)} />
                <IconButton icon={ArrowRight} label={`Move ${label} right`} size={14} disabled={right === order} onClick={() => set('islands', right)} />
              </span>
              {id === 'pill' ? (
                <Switch label={`Show ${label}`} checked={options.showPill} onChange={() => set('showPill', !options.showPill)} />
              ) : fixed ? (
                <span className="grid w-[38px] place-items-center text-faint" title={id === 'status' ? 'Switches below' : 'Always on the bar'}>
                  <Lock size={14} aria-label={id === 'status' ? 'Switches below' : 'Always on the bar'} />
                </span>
              ) : (
                <Switch label={`Show ${label}`} checked={there} onChange={() => change(id)} />
              )}
            </Item>
          );
        })}
      </ol>
      <p className="mt-5 text-[12.5px] font-semibold text-muted">Weather, sound and time</p>
      <ul className={LIST} aria-label="Weather, sound and time">
        {BAR_PARTS.filter(({ island }) => island === 'status').map(({ option, label, hint, icon: Icon }) => (
          <li key={option} className="flex items-center gap-3 border-b border-[var(--border)] py-2">
            <Icon size={17} className={cn('shrink-0', options[option] ? 'text-accent' : 'text-faint')} aria-hidden />
            <div className="min-w-0 flex-1">
              <p className={cn('text-[13px] font-medium', options[option] ? 'text-text' : 'text-muted')}>{label}</p>
              <p className="truncate text-[11.5px] text-muted" title={hint}>{hint}</p>
            </div>
            <Switch label={`Show ${label}`} checked={options[option]} onChange={() => set(option, !options[option])} />
          </li>
        ))}
      </ul>
      <div className="mt-4 flex items-center gap-4">
        <div className="min-w-0">
          <p className="text-[13px] font-medium text-text">Make room for all widgets</p>
          <p className="text-[11.5px] leading-snug text-muted">The widgets on the bar get a little smaller when it is full. What opens from them keeps its size. Otherwise some of them are left out.</p>
        </div>
        <Switch label="Make room for all widgets" checked={options.shrink} onChange={() => set('shrink', !options.shrink)} />
      </div>
      {dialog}
    </div>
  );
}
