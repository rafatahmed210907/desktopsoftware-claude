import { CheckCircle2, Minus, Plus, RotateCcw, ShieldAlert, Shapes } from 'lucide-react';
import { cn } from '../../lib/cn';
import type { DebloatItem } from '../../types/maintenance';
import { IconButton } from '../ui/Button';
import { Badge } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { CATEGORY_ICON, categoryTitle } from './layout';

interface CategoryCardProps {
  category: string;
  items: DebloatItem[];
  /** Grid placement classes from `bentoCells`. */
  span: string;
  noun: 'tweak' | 'app';
  selected: Set<string>;
  applied: Set<string>;
  reverting: string | null;
  onToggle: (item: DebloatItem) => void;
  onToggleAll: (items: DebloatItem[]) => void;
  onRevert: (item: DebloatItem) => void;
}

/**
 * One bento tile: a category's header with a select-all button and its items
 * as a compact, scrollable checklist. The category icon also sits large and
 * faint in the corner, which fills tiles with only a few items.
 */
export function CategoryCard({ category, items, span, noun, selected, applied, reverting, onToggle, onToggleAll, onRevert }: CategoryCardProps) {
  const Icon = CATEGORY_ICON[category] ?? Shapes;
  const title = categoryTitle(category);
  // Alternatives (choice groups) are never bulk-selected: only one may apply.
  const bulk = items.filter((item) => !item.choice);
  const allPicked = bulk.length > 0 && bulk.every((item) => selected.has(item.id));
  const picked = items.filter((item) => selected.has(item.id)).length;
  const done = items.filter((item) => applied.has(item.id)).length;

  return (
    <GlassCard padded={false} aria-label={title} className={cn('relative overflow-hidden', span)}>
      <Icon size={132} strokeWidth={1.1} className="pointer-events-none absolute -bottom-8 -right-8 text-text opacity-[0.05]" aria-hidden />
      <header className="relative flex items-center gap-3 px-4 pb-2.5 pt-4">
        <span className="grid h-9 w-9 shrink-0 place-items-center rounded-[12px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.12)' }}>
          <Icon size={17} aria-hidden />
        </span>
        <div className="min-w-0 flex-1">
          <h3 className="font-display text-[15px] font-semibold leading-tight tracking-tight text-text">{title}</h3>
          <p className="tabular truncate text-[11.5px] text-muted">
            {items.length} {noun}
            {items.length === 1 ? '' : 's'}
            {picked > 0 && <span className="font-semibold text-accent"> · {picked} selected</span>}
            {done > 0 && <span className="text-good"> · {done} applied</span>}
          </p>
        </div>
        {bulk.length > 0 && (
          <IconButton
            icon={allPicked ? Minus : Plus}
            label={allPicked ? `Clear ${title}` : `Select all in ${title}`}
            onClick={() => onToggleAll(bulk)}
            className="shrink-0 rounded-full border border-[var(--glass-border)]"
          />
        )}
      </header>
      <ul className="relative flex max-h-[340px] flex-col divide-y divide-[var(--border)] overflow-y-auto px-2 pb-2 [&>li]:shrink-0">
        {items.map((item) => (
          <ItemRow
            key={item.id}
            item={item}
            checked={selected.has(item.id)}
            applied={applied.has(item.id)}
            reverting={reverting === item.id}
            onToggle={() => onToggle(item)}
            onRevert={() => onRevert(item)}
          />
        ))}
      </ul>
    </GlassCard>
  );
}

function ItemRow({
  item,
  checked,
  applied,
  reverting,
  onToggle,
  onRevert,
}: {
  item: DebloatItem;
  checked: boolean;
  applied: boolean;
  reverting: boolean;
  onToggle: () => void;
  onRevert: () => void;
}) {
  return (
    <li>
      <label
        title={item.description}
        className={cn(
          'flex cursor-pointer items-start gap-2.5 rounded-[10px] px-2 py-2 transition-colors',
          checked ? 'bg-[rgb(var(--accent-rgb)/0.1)]' : 'hover:bg-[var(--hover)]',
        )}
      >
        <input type="checkbox" className="mt-[3px] shrink-0" checked={checked} onChange={onToggle} aria-label={`Select ${item.name}`} />
        <span className="min-w-0 flex-1">
          <span className="flex items-start gap-1.5">
            <span className="min-w-0 text-[12.5px] font-semibold leading-snug text-text">{item.name}</span>
            {item.privilege === 'elevated' && <ShieldAlert size={12} className="mt-[3px] shrink-0 text-warn" aria-label="Needs administrator" />}
            {item.recommendation === 'danger' && <Badge tone="bad">Risky</Badge>}
            {item.kind === 'scheduledTask' && <Badge tone="neutral">Task</Badge>}
          </span>
          <span className="line-clamp-2 text-[11.5px] leading-snug text-muted">{item.description}</span>
        </span>
        {applied && (
          <span className="flex shrink-0 items-center gap-0.5">
            <CheckCircle2 size={14} className="text-good" aria-label="Applied" />
            {item.kind !== 'appx' && (
              <IconButton
                icon={RotateCcw}
                size={13}
                label={reverting ? `Reverting ${item.name}` : `Revert ${item.name}`}
                disabled={reverting}
                onClick={(event) => {
                  // The row is a label: keep the click from toggling it.
                  event.preventDefault();
                  onRevert();
                }}
              />
            )}
          </span>
        )}
      </label>
    </li>
  );
}
