import { within } from '../lang/say';
import { Switch } from '../components/ui/Switch';
import { cn } from '../lib/cn';
import { ALL, targets, toggleMonitor } from './monitors';
import type { KeyboardMonitor } from './types';

/**
 * The monitors as they stand on the desk, to pick where the statistics or the
 * keys show, or to have them go where the mouse is.
 */
export function ScreensPicker({
  what,
  monitors,
  chosen,
  follow,
  compact = false,
  onChange,
  onFollow,
}: {
  what: 'keys' | 'statistics';
  monitors: KeyboardMonitor[];
  chosen: string[];
  follow: boolean;
  /** Smaller, for the Alt+W panel. */
  compact?: boolean;
  onChange: (chosen: string[]) => void;
  onFollow: (follow: boolean) => void;
}) {
  const named = within(what === 'keys' ? 'Keys' : 'Statistics');
  if (monitors.length === 0) return <p className="text-[12.5px] text-muted">No monitor was found. The {named} show on the main one.</p>;
  const left = Math.min(...monitors.map((m) => m.x));
  const top = Math.min(...monitors.map((m) => m.y));
  const width = Math.max(...monitors.map((m) => m.x + m.width)) - left;
  const height = Math.max(...monitors.map((m) => m.y + m.height)) - top;
  const on = targets(chosen, monitors);
  const everywhere = chosen.includes(ALL);
  const missing = !everywhere && chosen.some((key) => !monitors.some((m) => m.key === key));
  const tall = compact ? 84 : 140;
  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center justify-between gap-3">
        <span className="text-[12.5px] text-muted">
          Follow the mouse
          <span className="block text-[11px] text-faint">On the monitor the pointer is on</span>
        </span>
        <Switch label="Follow the mouse" checked={follow} onChange={() => onFollow(!follow)} />
      </div>
      <div
        role="group"
        aria-label={`Monitors that show the ${named}`}
        className={cn('relative mx-auto w-full', follow && 'pointer-events-none opacity-40')}
        inert={follow}
        style={{ aspectRatio: `${width} / ${height}`, maxWidth: Math.min(520, (tall * width) / height) }}
      >
        {monitors.map((monitor) => {
          const picked = on.includes(monitor.key);
          const name = monitor.name || 'Built-in screen';
          return (
            <button
              key={monitor.key}
              type="button"
              role="checkbox"
              aria-checked={picked}
              aria-label={`Display ${monitor.number}: ${name}${monitor.primary ? ', main screen' : ''}`}
              title={`${name}, ${monitor.width} × ${monitor.height}`}
              onClick={() => onChange(toggleMonitor(chosen, monitors, monitor.key))}
              className="absolute p-[2px]"
              style={{ left: `${((monitor.x - left) / width) * 100}%`, top: `${((monitor.y - top) / height) * 100}%`, width: `${(monitor.width / width) * 100}%`, height: `${(monitor.height / height) * 100}%` }}
            >
              <span
                className={cn(
                  'flex h-full w-full flex-col items-center justify-center overflow-hidden rounded-[10px] border px-1 transition-colors',
                  picked ? 'border-[var(--accent)] bg-[rgb(var(--accent-rgb)/0.14)]' : 'border-border hover:bg-[var(--hover)]',
                )}
              >
                <span className="font-display text-[20px] font-semibold leading-tight text-text">{monitor.number}</span>
                <span className="max-w-full truncate text-[11px] text-muted">{monitor.primary ? 'Main' : name}</span>
                {!compact && <span className={cn('max-w-full truncate text-[11px] font-medium', picked ? 'text-accent' : 'text-faint')}>{picked ? 'Shows' : 'Off'}</span>}
              </span>
            </button>
          );
        })}
      </div>
      <div className={cn('flex flex-wrap items-center justify-center gap-2', follow && 'pointer-events-none opacity-40')} inert={follow}>
        {[
          { label: 'Main screen', active: chosen.length === 0, value: [] },
          { label: 'All monitors', active: everywhere, value: [ALL] },
        ].map((choice) => (
          <button
            key={choice.label}
            type="button"
            aria-pressed={choice.active}
            onClick={() => onChange(choice.value)}
            className={cn(
              'rounded-full border px-3 py-1 text-[12px] font-medium transition-colors',
              choice.active ? 'border-transparent bg-accent text-[var(--on-accent)]' : 'border-[var(--border)] text-muted hover:text-text',
            )}
          >
            {choice.label}
          </button>
        ))}
      </div>
      {missing && <p className="text-[11.5px] text-muted">A monitor you chose is not connected. The choice is kept for when it is back.</p>}
    </div>
  );
}
