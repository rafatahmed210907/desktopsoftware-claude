import { told } from '../lang/say';
import { AlignVerticalSpaceAround, Rows3, StretchHorizontal } from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import { createContext, useContext, useState, type ReactNode } from 'react';
import { MASONRY_GRID } from '../lib/useMasonry';
import { MasonryCell } from '../components/ui/MasonryCell';
import { cn } from '../lib/cn';
import type { SystemSnapshot } from '../types/metrics';
import { SegmentedControl } from '../components/ui/SegmentedControl';
import { IdleSwitch } from './IdleSwitch';
import { ScreensPicker } from '../keyboard/ScreensPicker';
import type { KeyboardMonitor } from '../keyboard/types';
import { useScreenAnswer } from '../keyboard/useScreens';
import { prettyHotkey } from './keys';
import { METRIC_GROUPS, OVERLAY_METRICS } from './metrics';
import { ShortcutRecorder } from './ShortcutRecorder';
import type { OverlayFontColor, OverlayLayout, OverlaySettings } from './types';

export type ControlSection = 'metrics' | 'layout' | 'position' | 'monitors' | 'style' | 'shortcut';

const LAYOUTS: { value: OverlayLayout; label: string; hint: string; icon: LucideIcon }[] = [
  { value: 'stacked', label: 'Stacked', hint: 'Label and value rows', icon: Rows3 },
  { value: 'linear', label: 'Linear', hint: 'One line across', icon: StretchHorizontal },
  { value: 'double', label: 'Double', hint: 'Two lines', icon: AlignVerticalSpaceAround },
];

const POSITIONS: { label: string; x: number; y: number }[] = [
  { label: 'Top left', x: 0, y: 3 },
  { label: 'Top center', x: 50, y: 3 },
  { label: 'Top right', x: 100, y: 3 },
  { label: 'Bottom left', x: 0, y: 97 },
  { label: 'Bottom center', x: 50, y: 97 },
  { label: 'Bottom right', x: 100, y: 97 },
];

const COLORS: { value: OverlayFontColor; label: string; swatch: string }[] = [
  { value: 'white', label: 'White', swatch: 'var(--hud-white)' },
  { value: 'accent', label: 'Accent', swatch: 'var(--accent)' },
  { value: 'green', label: 'Green', swatch: 'var(--hud-green)' },
  { value: 'cyan', label: 'Cyan', swatch: 'var(--hud-cyan)' },
  { value: 'yellow', label: 'Yellow', swatch: 'var(--hud-yellow)' },
];

/** Page = bento cards in a masonry grid; panel = stacked cards. */
const Bento = createContext(false);

/** One card: a masonry cell on the page, a plain stacked card in the panel. */
function Cell({ span, children }: { span: string; children: ReactNode }) {
  return useContext(Bento) ? <MasonryCell className={span}>{children}</MasonryCell> : <>{children}</>;
}

function Block({ title, hint, children }: { title: string; hint?: string; children: ReactNode }) {
  const bento = useContext(Bento);
  return (
    <section
      className={cn('flex flex-col gap-2.5 rounded-[16px] border border-[var(--glass-border)] p-3.5', bento && 'panel glass p-4')}
      style={bento ? undefined : { background: 'var(--surface-sunken)' }}
    >
      <div>
        <h3 className="text-[13px] font-semibold text-text">{title}</h3>
        {hint && <p className="text-[11.5px] text-muted">{hint}</p>}
      </div>
      {children}
    </section>
  );
}

function Slider({ label, value, onChange }: { label: string; value: number; onChange: (value: number) => void }) {
  return (
    <label className="flex items-center gap-3 text-[12.5px] text-muted">
      <span className="w-[72px] shrink-0">{label}</span>
      <input
        type="range"
        min={0}
        max={100}
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
        className="h-1.5 flex-1 cursor-pointer accent-[var(--accent)]"
        aria-label={label}
      />
      <span className="tabular w-9 text-right font-semibold text-text">{value}</span>
    </label>
  );
}

/** Which monitors show the statistics; small in the panel. */
function Monitors({ settings, update }: { settings: OverlaySettings; update: (patch: Partial<OverlaySettings>) => unknown }) {
  const bento = useContext(Bento);
  const monitors = useScreenAnswer<KeyboardMonitor[]>('keyboard_monitors', settings.enabled) ?? [];
  return (
    <ScreensPicker
      what="statistics"
      compact={!bento}
      monitors={monitors}
      chosen={settings.monitors}
      follow={settings.followMouse}
      onChange={(chosen) => void update({ monitors: chosen })}
      onFollow={(followMouse) => void update({ followMouse })}
    />
  );
}

/**
 * The overlay options, used by the Alt+W control panel and the Overlay page.
 * `sections` picks which blocks show (the panel filters them with chips).
 */
export function OverlayControls({
  settings,
  update,
  snapshot,
  hotkeys,
  sections = ['metrics', 'layout', 'position', 'monitors', 'style', 'shortcut'],
  bento = false,
  columns = 'md:grid-cols-2 2xl:grid-cols-3',
}: {
  settings: OverlaySettings;
  /** Saves a change; resolves to the reason when it is refused. */
  update: (patch: Partial<OverlaySettings>) => Promise<string | null>;
  snapshot: SystemSnapshot | null;
  hotkeys: string[];
  sections?: ControlSection[];
  /** Lay the cards out as a masonry bento (the Overlay page). */
  bento?: boolean;
  /** Column classes for the bento grid. */
  columns?: string;
}) {
  const [shortcutError, setShortcutError] = useState<string | null>(null);
  const setShortcut = async (hotkey: string) => {
    setShortcutError(null);
    setShortcutError(await update({ hotkey }));
  };
  const show = (section: ControlSection) => sections.includes(section);
  const toggleMetric = (id: string) =>
    update({ metrics: settings.metrics.includes(id) ? settings.metrics.filter((item) => item !== id) : [...settings.metrics, id] });

  return (
    <Bento.Provider value={bento}>
    <div className={bento ? cn(MASONRY_GRID, 'grid-cols-1', columns) : 'flex flex-col gap-3'}>
      {show('monitors') && (
        <Cell span="">
          <Block title="Monitors" hint="Where the statistics show.">
            <Monitors settings={settings} update={update} />
          </Block>
        </Cell>
      )}

      {show('metrics') &&
        METRIC_GROUPS.map((group) => {
          const metrics = OVERLAY_METRICS.filter((metric) => metric.group === group);
          const on = metrics.filter((metric) => settings.metrics.includes(metric.id)).length;
          return (
            <Cell key={group} span="">
              <Block title={group === 'FPS' ? 'Frame rate' : told(group)} hint={`${on} of ${metrics.length} shown · live values from this PC`}>
                <ul className="flex flex-col divide-y divide-[var(--border)]">
                  {metrics.map((metric) => {
                    const checked = settings.metrics.includes(metric.id);
                    const live = snapshot ? metric.read(snapshot) : null;
                    const reason = snapshot && live === null ? metric.reason?.(snapshot) : null;
                    return (
                      <li key={metric.id}>
                        <label className="flex cursor-pointer items-start gap-2.5 rounded-[8px] px-1.5 py-2 transition-colors hover:bg-[var(--hover)]">
                          <input type="checkbox" className="mt-[2px] shrink-0" checked={checked} onChange={() => toggleMetric(metric.id)} aria-label={`Show ${metric.label}`} />
                          <span className="min-w-0 flex-1">
                            <span className="block text-[12.5px] font-medium text-text">
                              {metric.label} <span className="text-faint">({metric.short})</span>
                            </span>
                            {reason && <span className="block text-[11px] leading-snug text-muted">{reason}.</span>}
                          </span>
                          <span className="tabular shrink-0 truncate text-right text-[12px] font-semibold text-muted" style={{ maxWidth: 140 }}>
                            {live ?? 'N/A'}
                          </span>
                        </label>
                      </li>
                    );
                  })}
                </ul>
              </Block>
            </Cell>
          );
        })}

      {show('layout') && (
        <Cell span="">
        <Block title="Layout" hint="How the numbers are arranged.">
          <div className="grid grid-cols-3 gap-2">
            {LAYOUTS.map(({ value, label, hint, icon: Icon }) => {
              const active = settings.layout === value;
              return (
                <button
                  key={value}
                  type="button"
                  aria-pressed={active}
                  onClick={() => update({ layout: value })}
                  className={cn(
                    'flex flex-col items-start gap-1.5 rounded-[12px] border p-2.5 text-left transition-colors',
                    active ? 'border-[rgb(var(--accent-rgb)/0.7)] bg-[rgb(var(--accent-rgb)/0.12)]' : 'border-[var(--border)] hover:bg-[var(--hover)]',
                  )}
                >
                  <Icon size={16} className={active ? 'text-accent' : 'text-muted'} aria-hidden />
                  <span className="text-[12.5px] font-semibold text-text">{label}</span>
                  <span className="text-[11px] leading-snug text-muted">{hint}</span>
                </button>
              );
            })}
          </div>
        </Block>
        </Cell>
      )}

      {show('position') && (
        <Cell span="">
        <Block title="Position" hint="Where it sits on the screen. Drag the sliders for any spot.">
          <div className="grid grid-cols-3 gap-1.5">
            {POSITIONS.map((spot) => {
              const active = settings.x === spot.x && settings.y === spot.y;
              return (
                <button
                  key={spot.label}
                  type="button"
                  aria-pressed={active}
                  onClick={() => update({ x: spot.x, y: spot.y })}
                  className={cn(
                    'rounded-full border px-2 py-1 text-[11.5px] font-medium transition-colors',
                    active ? 'border-transparent bg-accent text-[var(--on-accent)]' : 'border-[var(--border)] text-muted hover:text-text',
                  )}
                >
                  {spot.label}
                </button>
              );
            })}
          </div>
          <Slider label="Horizontal" value={settings.x} onChange={(x) => update({ x })} />
          <Slider label="Vertical" value={settings.y} onChange={(y) => update({ y })} />
        </Block>
        </Cell>
      )}

      {show('style') && (
        <Cell span="">
        <Block title="Style">
          <Slider label="Background" value={settings.opacity} onChange={(opacity) => update({ opacity })} />
          <IdleSwitch what="statistics" checked={settings.hideIdle} onChange={(hideIdle) => void update({ hideIdle })} />
          <div className="flex items-center justify-between gap-3">
            <span className="text-[12.5px] text-muted">Font size</span>
            <SegmentedControl
              label="Font size"
              size="sm"
              value={settings.fontSize}
              onChange={(fontSize) => update({ fontSize })}
              options={[
                { value: 'small', label: 'Small' },
                { value: 'standard', label: 'Standard' },
                { value: 'large', label: 'Large' },
              ]}
            />
          </div>
          <div className="flex items-center justify-between gap-3">
            <span className="text-[12.5px] text-muted">Font color</span>
            <div className="flex gap-1.5">
              {COLORS.map((color) => (
                <button
                  key={color.value}
                  type="button"
                  title={color.label}
                  aria-label={`Font color ${color.label}`}
                  aria-pressed={settings.fontColor === color.value}
                  onClick={() => update({ fontColor: color.value })}
                  className={cn('grid h-7 w-7 place-items-center rounded-full border-2 transition-transform', settings.fontColor === color.value ? 'scale-110 border-[var(--accent)]' : 'border-transparent')}
                >
                  <span className="h-4 w-4 rounded-full ring-1 ring-black/20" style={{ background: color.swatch }} />
                </button>
              ))}
            </div>
          </div>
        </Block>
        </Cell>
      )}

      {show('shortcut') && (
        <Cell span="">
        <Block title="Shortcut" hint="Opens and closes these controls from anywhere.">
          <ShortcutRecorder hotkey={settings.hotkey} error={shortcutError} onRecord={() => setShortcutError(null)} onSave={setShortcut} />
          <p className="text-[11px] font-medium text-faint">Or pick one</p>
          <div className="flex flex-wrap gap-1.5">
            {hotkeys.map((hotkey) => (
              <button
                key={hotkey}
                type="button"
                aria-pressed={settings.hotkey === hotkey}
                onClick={() => void setShortcut(hotkey)}
                className={cn(
                  'rounded-[8px] border px-2.5 py-1 font-mono text-[12px] transition-colors',
                  settings.hotkey === hotkey ? 'border-transparent bg-accent text-[var(--on-accent)]' : 'border-[var(--border)] text-muted hover:text-text',
                )}
              >
                {prettyHotkey(hotkey)}
              </button>
            ))}
          </div>
        </Block>
        </Cell>
      )}
    </div>
    </Bento.Provider>
  );
}
