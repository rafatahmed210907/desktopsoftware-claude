import { Copy, MousePointerClick, RotateCcw, Save, Undo2, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties } from 'react';
import { springSoft } from '../../lib/motion';
import { same } from '../../lib/same';
import { useBarEditor } from '../../stores/barEditor';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { Button, IconButton } from '../ui/Button';
import { GlassCard } from '../ui/GlassCard';
import { DesktopPreview, IslandPill } from './DesktopPreview';
import { islandInfo } from './catalog';
import { changed, formOf, partsOf, PLAIN, withForm } from './forms';
import type { Part } from './forms';
import { groupOf } from './groups';
import { barWidth, useRendering } from './rendering';
import { shownValue } from './settings';
import { useWallpaper } from './useWallpaper';

/** The whole bar is laid out anew no more often than this while a slider moves. The widget beside the sliders follows at once. */
const BAR_MS = 120;
const Bar = memo(DesktopPreview);

function useCalm<T>(value: T, wait: number): T {
  const [calm, setCalm] = useState(value);
  const last = useRef(0);
  useEffect(() => {
    const timer = window.setTimeout(() => {
      last.current = performance.now();
      setCalm(value);
    }, Math.max(0, last.current + wait - performance.now()));
    return () => window.clearTimeout(timer);
  }, [value, wait]);
  return calm;
}

/** Around the widget on the stage, in painted pixels. */
const MARGIN = 26;

/** The chosen widget on your wallpaper, up to twice as large as life. */
function Stage({ id, options }: { id: string; options: WidgetOptions }) {
  const wallpaper = useWallpaper();
  const { rendering } = useRendering(options);
  const width = rendering ? barWidth(rendering, [id], options.forms) + 2 * MARGIN : 200;
  return (
    <div className="h-full min-h-[132px] overflow-hidden rounded-[16px] border border-[var(--glass-border)]" style={{ containerType: 'inline-size', background: 'var(--mesh)' }}>
      <div
        className="grid h-full place-items-center bg-cover bg-center"
        style={{ '--u': `min(2px, ${100 / width}cqw)`, backgroundColor: wallpaper.color ?? undefined, backgroundImage: wallpaper.image ? `url("${wallpaper.image}")` : undefined } as CSSProperties}
      >
        {rendering && <IslandPill ids={[id]} options={options} rendering={rendering} />}
      </div>
    </div>
  );
}

function Slider({ part, value, onChange }: { part: Part; value: number; onChange: (value: number) => void }) {
  const said = shownValue(value, part);
  return (
    <div className="flex items-center gap-4 border-t border-[var(--border)] py-2.5 first:border-t-0">
      <div className="min-w-0 flex-1">
        <p className="text-[13px] font-medium text-text">{part.label}</p>
        <p className="text-[11.5px] leading-snug text-muted">{part.hint}</p>
      </div>
      <input
        type="range" min={part.min} max={part.max} step={part.step} value={value} aria-label={part.label} aria-valuetext={said}
        onChange={(event) => onChange(Number(event.target.value))} className="h-1.5 w-40 cursor-pointer accent-[var(--accent)]"
      />
      <span className="tabular w-12 text-right text-[12.5px] font-semibold text-text">{said}</span>
      <span className="w-7">
        {value !== PLAIN[part.key] && <IconButton icon={RotateCcw} label={`Back to default: ${part.label}`} size={13} onClick={() => onChange(PLAIN[part.key])} />}
      </span>
    </div>
  );
}

/** The sliders for one widget. */
function Details({ id, options, change }: { id: string; options: WidgetOptions; change: (forms: WidgetOptions['forms']) => void }) {
  const choose = useBarEditor((s) => s.choose);
  const { label, icon: Icon } = islandInfo(id);
  const form = formOf(options.forms, id);
  const shared = groupOf(options, id) >= 0;
  return (
    <div className="px-2 pb-1 pt-3">
      <div className="flex items-center gap-2.5">
        <Icon size={17} className="shrink-0 text-accent" aria-hidden />
        <h3 className="min-w-0 flex-1 text-[14px] font-semibold text-text">{label}</h3>
        <Button size="sm" variant="ghost" icon={Copy} onClick={() => change(options.islands.reduce((forms, one) => withForm(forms, one, form), options.forms))}>Same for all widgets</Button>
        <Button size="sm" variant="ghost" icon={RotateCcw} disabled={!options.forms[id]} onClick={() => change(withForm(options.forms, id, PLAIN))}>Back to default</Button>
        <IconButton icon={X} label="Close the editor" size={15} onClick={() => choose(null)} />
      </div>
      <div className="mt-2 grid grid-cols-1 gap-x-6 gap-y-3 lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
        <Stage id={id} options={options} />
        <div>
          {partsOf(id).map((part) => <Slider key={part.key} part={part} value={form[part.key]} onChange={(value) => change(changed(options, id, part.key, value))} />)}
          {shared && <p className="pt-1 text-[11.5px] text-muted">It is combined with others, so all of them get the same corners.</p>}
        </div>
      </div>
    </div>
  );
}

/** The bar as it will look, with the sliders for the widget that was clicked. Nothing changes on the desktop before Save. */
export function BarEditor({ options }: { options: WidgetOptions }) {
  const running = useWidgetsStore((s) => s.status?.running ?? false);
  const set = useWidgetsStore((s) => s.set);
  const { chosen, draft, choose, setDraft } = useBarEditor();
  const card = useRef<HTMLDivElement>(null);
  const saved = options.forms;
  const shown = useMemo(() => (draft ? { ...options, forms: draft } : options), [draft, options]);
  const calm = useCalm(shown, BAR_MS);
  const dirty = draft !== null && !same(draft, saved);
  const open = chosen !== null && options.islands.includes(chosen) ? chosen : null;
  const toggle = useCallback((id: string) => choose(useBarEditor.getState().chosen === id ? null : id), [choose]);
  useEffect(() => {
    // From the list further down the page.
    if (open) card.current?.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
  }, [open]);
  const save = () => {
    if (draft) set('forms', draft);
    setDraft(null);
  };
  return (
    <div ref={card} className="scroll-mt-16">
      <GlassCard padded={false} className="p-2.5">
        <Bar options={calm} panels={false} chosen={open} onChoose={toggle} />
        <AnimatePresence initial={false}>
          {open && (
            <motion.div key="details" initial={{ height: 0, opacity: 0 }} animate={{ height: 'auto', opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={springSoft} className="overflow-hidden">
              <Details id={open} options={shown} change={setDraft} />
            </motion.div>
          )}
        </AnimatePresence>
        <div className="flex min-h-9 flex-wrap items-center gap-2 px-2 pt-2">
          {dirty ? (
            <>
              <p role="status" className="min-w-0 flex-1 text-[12px] text-text">Not saved yet. Your desktop changes when you save.</p>
              <Button size="sm" variant="ghost" icon={Undo2} onClick={() => setDraft(null)}>Discard</Button>
              <Button size="sm" variant="primary" icon={Save} onClick={save}>Save</Button>
            </>
          ) : (
            <p className="flex min-w-0 flex-1 items-center gap-1.5 text-[11.5px] text-muted">
              <MousePointerClick size={13} className="shrink-0" aria-hidden />
              {running ? 'Click a widget to change its size, room and corners. Other options change your desktop right away.' : 'Click a widget to change its size, room and corners. It is used when you turn the widgets on.'}
            </p>
          )}
        </div>
      </GlassCard>
    </div>
  );
}

/** In the list of options, for those who look for it there. */
export function OpenBarEditor({ options }: { options: WidgetOptions }) {
  const choose = useBarEditor((s) => s.choose);
  return <Button size="sm" onClick={() => choose(options.islands.includes('apps') ? 'apps' : (options.islands[0] ?? null))}>Open the editor</Button>;
}
