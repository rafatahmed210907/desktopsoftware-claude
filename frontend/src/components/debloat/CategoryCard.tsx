import { Minus, Plus, RotateCcw, ShieldAlert, Shapes } from 'lucide-react';
import { cn } from '../../lib/cn';
import type { DebloatItem } from '../../types/maintenance';
import { IconButton } from '../ui/Button';
import { Badge } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { CATEGORY_ICON, categoryTitle } from './layout';
import { STATE_META, type ItemState, type StatusView } from './status';

interface CategoryCardProps {
  category: string;
  items: DebloatItem[];
  /** Grid placement classes from `bentoCells`. */
  span: string;
  noun: 'tweak' | 'app';
  selected: Set<string>;
  status: StatusView;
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
export function CategoryCard({ category, items, span, noun, selected, status, reverting, onToggle, onToggleAll, onRevert }: CategoryCardProps) {
  const Icon = CATEGORY_ICON[category] ?? Shapes;
  const title = categoryTitle(category);
  // Alternatives (choice groups) are never bulk-selected: only one may apply.
  // Nothing to do for items already in effect, removed or not on this PC.
  const bulk = items.filter((item) => !item.choice && !['active', 'removed', 'absent'].includes(status.stateOf(item.id) ?? ''));
  const allPicked = bulk.length > 0 && bulk.every((item) => selected.has(item.id));
  const picked = items.filter((item) => selected.has(item.id)).length;
  const count = (state: ItemState) => items.filter((item) => status.stateOf(item.id) === state).length;
  const done = count('active') + count('removed');
  const failed = count('failed');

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
            {done > 0 && <span className="text-good"> · {done} {noun === 'app' ? 'removed' : 'active'}</span>}
            {failed > 0 && <span className="font-semibold text-bad"> · {failed} failed</span>}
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
            state={status.stateOf(item.id)}
            revertible={status.revertible.has(item.id)}
            failure={status.failure(item.id)}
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
  state,
  revertible,
  failure,
  reverting,
  onToggle,
  onRevert,
}: {
  item: DebloatItem;
  checked: boolean;
  state: ItemState | null;
  revertible: boolean;
  failure: string | undefined;
  reverting: boolean;
  onToggle: () => void;
  onRevert: () => void;
}) {
  const meta = state ? STATE_META[state] : null;
  // Nothing to select when the app isn't on this PC.
  const disabled = state === 'absent';
  return (
    <li>
      <label
        title={failure ? `Last attempt failed: ${failure}` : item.description}
        className={cn(
          'relative flex items-start gap-2.5 rounded-[10px] px-2 py-2 transition-colors',
          disabled ? 'cursor-default opacity-55' : 'cursor-pointer',
          checked ? 'bg-[rgb(var(--accent-rgb)/0.1)]' : !disabled && 'hover:bg-[var(--hover)]',
        )}
        style={meta && !checked && !disabled ? { background: `rgb(${meta.rgb} / 0.09)` } : undefined}
      >
        {/* A colored edge plus a labeled chip: the state never relies on color alone. */}
        {meta && !disabled && <span className="absolute inset-y-1.5 left-0 w-[3px] rounded-full" style={{ background: meta.color }} aria-hidden />}
        <input type="checkbox" className="mt-[3px] shrink-0" checked={checked} disabled={disabled} onChange={onToggle} aria-label={`Select ${item.name}`} />
        <span className="min-w-0 flex-1">
          <span className="flex flex-wrap items-start gap-1.5">
            <span className="min-w-0 text-[12.5px] font-semibold leading-snug text-text">{item.name}</span>
            {item.privilege === 'elevated' && <ShieldAlert size={12} className="mt-[3px] shrink-0 text-warn" aria-label="Needs administrator" />}
            {item.recommendation === 'danger' && <Badge tone="bad">Risky</Badge>}
            {item.kind === 'scheduledTask' && <Badge tone="neutral">Task</Badge>}
            {meta && (
              <span
                className="inline-flex h-5 items-center rounded-full px-1.5 text-[10.5px] font-semibold"
                style={{ color: meta.color, background: `rgb(${meta.rgb} / 0.16)` }}
              >
                {meta.label}
              </span>
            )}
          </span>
          <span className="line-clamp-2 text-[11.5px] leading-snug text-muted">{failure ? `Failed: ${failure}` : item.description}</span>
        </span>
        {revertible && state === 'active' && item.kind !== 'appx' && (
          <IconButton
            icon={RotateCcw}
            size={13}
            label={reverting ? `Reverting ${item.name}` : `Revert ${item.name}`}
            disabled={reverting}
            className="shrink-0"
            onClick={(event) => {
              // The row is a label: keep the click from toggling it.
              event.preventDefault();
              onRevert();
            }}
          />
        )}
      </label>
    </li>
  );
}
