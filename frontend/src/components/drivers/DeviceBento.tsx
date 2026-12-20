import { motion } from 'motion/react';
import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { staggerChildren } from '../../lib/motion';
import { MASONRY_GRID } from '../../lib/useMasonry';
import { MasonryCell } from '../ui/MasonryCell';
import type { DriverCategory } from '../../types/drivers';
import { GlassCard } from '../ui/GlassCard';
import { CATEGORY_META, CATEGORY_ORDER, type GroupedItem, packTiles } from './meta';

/** Static class names, so Tailwind sees every one of them. */
const SPAN: Record<number, string> = {
  4: 'xl:col-span-4',
  6: 'xl:col-span-6',
  8: 'xl:col-span-8',
  10: 'xl:col-span-10',
  12: 'xl:col-span-12 md:col-span-2',
};

/** Devices grouped into one bento tile per category. */
export function DeviceBento({ items, renderRow }: { items: GroupedItem[]; renderRow: (entry: GroupedItem) => ReactNode }) {
  const byCategory = new Map<DriverCategory, GroupedItem[]>();
  items.forEach((entry) => {
    const key = entry.item.device.category;
    byCategory.set(key, [...(byCategory.get(key) ?? []), entry]);
  });
  const groups = CATEGORY_ORDER.filter((key) => byCategory.has(key)).map((key) => [key, byCategory.get(key) ?? []] as const);
  const widths = packTiles(groups.map(([, entries]) => entries.length));

  return (
    <motion.div variants={staggerChildren} initial="hidden" animate="show" className={cn(MASONRY_GRID, 'grid-cols-1 md:grid-cols-2 xl:grid-cols-12')}>
      {groups.map(([key, entries], index) => {
        const meta = CATEGORY_META[key];
        const Icon = meta.icon;
        const width = widths[index] ?? 12;
        const tile = { span: SPAN[width] ?? SPAN[12], columns: width >= 8 && entries.length > 2 };
        const devices = entries.reduce((sum, entry) => sum + entry.count, 0);
        const attention = entries.filter(({ item }) => !item.ignored && item.status !== 'upToDate' && item.status !== 'unchecked').length;
        const unchecked = entries.some(({ item }) => item.status === 'unchecked');
        return (
          <MasonryCell key={key} className={tile.span}>
          <GlassCard padded={false} aria-label={meta.label} className="relative overflow-hidden">
            <Icon size={140} strokeWidth={1.1} className="pointer-events-none absolute -bottom-8 -right-8 text-text opacity-[0.05]" aria-hidden />
            <header className="relative flex items-center gap-3 px-4 pb-3 pt-4">
              <span className="grid h-9 w-9 shrink-0 place-items-center rounded-[12px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.12)' }}>
                <Icon size={17} aria-hidden />
              </span>
              <div className="min-w-0 flex-1">
                <h3 className="font-display text-[15px] font-semibold leading-tight tracking-tight text-text">{meta.label}</h3>
                <p className="tabular text-[11.5px] text-muted">
                  {devices} device{devices === 1 ? '' : 's'}
                  {attention > 0 ? (
                    <span className="font-semibold text-warn"> · {attention} need attention</span>
                  ) : unchecked ? (
                    <span> · not checked yet</span>
                  ) : (
                    <span className="text-good"> · all up to date</span>
                  )}
                </p>
              </div>
            </header>
            {/* auto-rows-max: rows keep their height and the list scrolls; the rows clip
                their own content, which would otherwise let the grid squash them. */}
            <ul className={cn('relative grid max-h-[480px] auto-rows-max content-start gap-2 overflow-y-auto px-3 pb-3', tile.columns && 'lg:grid-cols-2')}>
              {entries.map(renderRow)}
            </ul>
          </GlassCard>
          </MasonryCell>
        );
      })}
    </motion.div>
  );
}
