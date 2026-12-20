import { motion } from 'motion/react';
import { fadeRise, staggerChildren } from '../../lib/motion';
import type { DriverCategory, ScanItem } from '../../types/drivers';
import { GlassCard } from '../ui/GlassCard';
import { CATEGORY_META, STATUS_META, groupItems, vendorOf } from './meta';
import type { GroupedItem } from './meta';

/** The component types a user recognizes as "their PC". */
const SHOWN: DriverCategory[] = ['processor', 'display', 'audio', 'network', 'storage', 'bluetooth'];

const DOT: Record<string, string> = { warn: 'var(--warn)', bad: 'var(--bad)', good: 'var(--good)', accent: 'var(--accent)', neutral: 'var(--faint)' };

function Line({ group }: { group: GroupedItem }) {
  const { device, status } = group.item;
  const vendor = vendorOf(device);
  const meta = STATUS_META[status];
  return (
    <li className="flex min-w-0 items-center gap-2">
      <span className="h-1.5 w-1.5 shrink-0 rounded-full" style={{ background: DOT[meta.tone] }} title={meta.label} aria-label={meta.label} />
      <span className="min-w-0 flex-1">
        <span className="block truncate text-[12.5px] font-medium text-text">
          {device.name}
          {group.count > 1 && <span className="text-faint"> ×{group.count}</span>}
        </span>
        <span className="block truncate text-[11px] text-muted">
          {device.version ? `Driver ${device.version}` : 'No driver'}
          {device.date && ` · ${device.date}`}
        </span>
      </span>
      {vendor && (
        <span className="shrink-0 rounded-full px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-muted" style={{ background: 'var(--surface-2)', border: '1px solid var(--glass-border)' }}>
          {vendor}
        </span>
      )}
    </li>
  );
}

/** "This PC": the main hardware in the machine and the driver each one uses. */
export function HardwareOverview({ items }: { items: ScanItem[] }) {
  const real = items.filter((item) => !item.device.isVirtual);
  const tiles = SHOWN.map((category) => ({ category, groups: groupItems(real.filter((item) => item.device.category === category)) })).filter(
    (tile) => tile.groups.length > 0,
  );
  if (tiles.length === 0) return null;
  return (
    <GlassCard title="This PC" subtitle="The hardware in this computer and the driver each part is using.">
      <motion.div variants={staggerChildren} initial="hidden" animate="show" className="grid gap-2.5 sm:grid-cols-2 xl:grid-cols-3">
        {tiles.map(({ category, groups }) => {
          const Icon = CATEGORY_META[category].icon;
          return (
            <motion.section key={category} variants={fadeRise} className="flex min-w-0 flex-col gap-2 rounded-[var(--r-md)] p-3.5" style={{ background: 'var(--surface-sunken)' }}>
              <h3 className="flex items-center gap-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-faint">
                <Icon size={14} className="text-accent" aria-hidden />
                {CATEGORY_META[category].label}
              </h3>
              <ul className="flex flex-col gap-2">
                {groups.slice(0, 4).map((group) => (
                  <Line key={`${group.item.device.deviceId}-${group.count}`} group={group} />
                ))}
                {groups.length > 4 && <li className="text-[11px] text-faint">+{groups.length - 4} more below</li>}
              </ul>
            </motion.section>
          );
        })}
      </motion.div>
    </GlassCard>
  );
}
