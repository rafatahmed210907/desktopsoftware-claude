import { locale } from '../../lang/say';
import { ExternalLink, FolderOpen, LockKeyhole, Monitor, Move, Trash2, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { CSSProperties, KeyboardEvent, PointerEvent, ReactNode } from 'react';
import { invoke } from '../../lib/bridge';
import { cn } from '../../lib/cn';
import { openPath } from '../../lib/links';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { DeskItem, DeskKind, DeskPicture, DeskSize, DeskStyle, WidgetOptions, WidgetScreen } from '../../types/widgets';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { SegmentedControl } from '../ui/SegmentedControl';
import { Switch } from '../ui/Switch';
import { areaOf, cleanText, freePlace, inside, kindInfo, KINDS, localSeconds, MOST_CARDS, newItem, place, put, sizeOf, snap, TEXT_MOST, unitOf } from './desk';
import type { Box } from './desk';
import { css } from './rendering';
import { CLOCKS } from './settings';
import { useCards, useDarkBehind } from './useCards';
import { useWallpaper } from './useWallpaper';
import { Note } from './WidgetsFrame';

type Tab = 'desktop' | 'lock';
const TABS: { value: Tab; label: string; icon: typeof Monitor }[] = [
  { value: 'desktop', label: 'Desktop', icon: Monitor },
  { value: 'lock', label: 'Lock screen', icon: LockKeyhole },
];
const SIZES: { value: DeskSize; label: string }[] = [
  { value: 'small', label: 'Small' }, { value: 'medium', label: 'Medium' }, { value: 'large', label: 'Large' },
];
const STYLES: { value: DeskStyle; label: string }[] = [
  { value: 'glass', label: 'Glass' }, { value: 'dark', label: 'Dark' }, { value: 'light', label: 'Light' }, { value: 'plain', label: 'None' },
];
/** Used in the browser and while Windows hasn't said which screens there are. */
const ANY_SCREEN: Pick<WidgetScreen, 'key' | 'x' | 'y' | 'width' | 'height' | 'dpi'> = { key: '', x: 0, y: 0, width: 1920, height: 1080 };
const messageOf = (failure: unknown) => (failure instanceof Error ? failure.message : String(failure));
/** A press that moves less than this is only a click. */
const SLIP = 4;

/** `share` of the preview's width. */
const wide = (pixels: number, screen: { width: number }) => `${((pixels / screen.width) * 100).toFixed(3)}cqw`;

interface StageCard {
  index: number;
  item: DeskItem;
  box: Box;
}

/** One card: its glass, and the picture the widgets have painted. */
function Card({ card, picture, screen, unit, chosen, onChoose, onDrag, onKey, onRemove }: {
  card: StageCard; picture: DeskPicture | undefined; screen: { width: number; height: number }; unit: number; chosen: boolean;
  onChoose: () => void; onDrag: (event: PointerEvent<HTMLButtonElement>) => void; onKey: (event: KeyboardEvent<HTMLButtonElement>) => void; onRemove: () => void;
}) {
  const { box, item } = card;
  const ground = picture?.ground;
  const { label } = kindInfo(item.kind);
  const where: CSSProperties = { left: `${(box.x / screen.width) * 100}%`, top: `${(box.y / screen.height) * 100}%`, width: `${(box.w / screen.width) * 100}%`, height: `${(box.h / screen.height) * 100}%` };
  // Its corner sticks out, unless the edge of the screen would cut it off.
  const corner: CSSProperties = { top: box.y / screen.height > 0.03 ? -9 : 2, right: (box.x + box.w) / screen.width < 0.985 ? -9 : 2 };
  const style: CSSProperties = {
    borderRadius: wide((picture?.radius ?? 14) * unit, screen), touchAction: 'none',
    ...(ground ? { background: `linear-gradient(${css(ground.top)}, ${css(ground.bottom)})`, backdropFilter: `blur(${wide(36, screen)}) saturate(1.35)`, boxShadow: `inset 0 0 0 1px ${css(ground.rim)}` } : {}),
    outline: chosen ? '2px solid var(--accent)' : undefined, outlineOffset: 2,
  };
  return (
    <div className="group absolute" style={where}>
      <button
        type="button" data-card aria-pressed={chosen} aria-label={`${label} card`} style={style} onFocus={onChoose} onClick={onChoose} onPointerDown={onDrag} onKeyDown={onKey}
        className={cn('absolute inset-0 cursor-grab overflow-hidden active:cursor-grabbing', !picture && 'grid place-items-center border border-dashed border-[var(--border-strong)] bg-surface text-[11px] text-muted')}
      >
        {picture ? <img src={picture.image} alt="" draggable={false} className="pointer-events-none h-full w-full" /> : label}
      </button>
      <button
        type="button" aria-label={`Remove ${label} card`} title="Remove this card" onClick={onRemove} style={{ ...corner, boxShadow: 'var(--elev-1)' }}
        className={cn(
          'absolute z-10 grid h-[22px] w-[22px] place-items-center rounded-full border border-[var(--border-strong)] bg-[var(--bg)] text-text transition-[opacity,background-color,color] hover:border-transparent hover:bg-bad hover:text-[var(--hud-white)] focus-visible:opacity-100',
          chosen ? 'opacity-100' : 'opacity-70 group-hover:opacity-100',
        )}
      >
        <X size={13} strokeWidth={2.5} aria-hidden />
      </button>
    </div>
  );
}

/** Where Windows writes the time on the lock screen; cards should stay clear of it. */
function WindowsClock() {
  const now = new Date();
  return (
    <div className="pointer-events-none absolute left-1/2 top-[9%] -translate-x-1/2 rounded-[1cqw] border border-dashed px-[2.5cqw] py-[0.8cqw] text-center" style={{ borderColor: 'var(--hud-white)', color: 'var(--hud-white)', textShadow: 'var(--elev-1)' }}>
      <p className="font-display font-semibold leading-none" style={{ fontSize: '7cqw' }}>{now.toLocaleTimeString(locale(), { hour: 'numeric', minute: '2-digit' })}</p>
      <p className="mt-[0.6cqw]" style={{ fontSize: '1.5cqw' }}>{now.toLocaleDateString(locale(), { weekday: 'long', day: 'numeric', month: 'long' })}</p>
      <p style={{ fontSize: '1.05cqw' }}>This clock belongs to Windows</p>
    </div>
  );
}

function Line({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1.5">
      <span className="text-[12.5px] font-medium text-text">{title}</span>
      {children}
    </div>
  );
}

/** Everything about the chosen card but its place. */
function CardOptions({ item, town, clock, onClock, onChange, onRemove }: { item: DeskItem; town: boolean; clock: WidgetOptions['clock']; onClock: (clock: WidgetOptions['clock']) => void; onChange: (patch: Partial<DeskItem>) => void; onRemove: () => void }) {
  const [error, setError] = useState<string | null>(null);
  const { label, hint } = kindInfo(item.kind);
  const choose = async () => {
    setError(null);
    try {
      const file = await invoke<string | null>('widgets_choose_picture');
      if (file) onChange({ file });
    } catch (failure) {
      setError(messageOf(failure));
    }
  };
  return (
    <div className="flex flex-col gap-3.5">
      <div>
        <h4 className="text-[14px] font-semibold text-text">{label}</h4>
        <p className="text-[11.5px] leading-snug text-muted">{item.kind === 'weather' && !town ? 'Choose a town first, under Weather & accounts.' : hint}</p>
      </div>
      <Line title="Size"><SegmentedControl size="sm" label="Size of the card" options={SIZES} value={item.size} onChange={(size) => onChange({ size })} /></Line>
      {item.kind !== 'picture' && <Line title="Background"><SegmentedControl size="sm" label="Background of the card" options={STYLES} value={item.style} onChange={(style) => onChange({ style })} /></Line>}
      {item.kind === 'clock' && <Line title="Show seconds"><Switch label="Show seconds" checked={item.seconds} onChange={() => onChange({ seconds: !item.seconds })} /></Line>}
      {item.kind === 'clock' && (
        <div className="flex flex-col gap-1.5">
          <Line title="Time format"><SegmentedControl size="sm" label="Time format" options={CLOCKS.map(([value, name]) => ({ value, label: name }))} value={clock} onChange={onClock} /></Line>
          <p className="text-[11.5px] leading-snug text-muted">For every clock of the widgets, the bar included.</p>
        </div>
      )}
      {item.kind === 'title' && (
        <label className="flex flex-col gap-1.5 text-[12.5px] font-medium text-text">
          Text
          <input className="field" value={item.text} maxLength={40} placeholder="The day of the week" onChange={(event) => onChange({ text: cleanText(event.target.value) })} />
        </label>
      )}
      {item.kind === 'folder' && (
        <>
          <label className="flex flex-col gap-1.5 text-[12.5px] font-medium text-text">
            Name
            <input className="field" value={item.text} maxLength={40} placeholder="New folder" onChange={(event) => onChange({ text: cleanText(event.target.value) })} />
          </label>
          <p className="text-[11.5px] leading-snug text-muted">
            {item.apps.length === 0 ? 'Nothing in it yet.' : item.apps.length === 1 ? '1 app in it.' : `${item.apps.length} apps in it.`} Click the folder on the desktop to open it, and right-click an app in it to take it out.
          </p>
        </>
      )}
      {item.kind === 'note' && (
        <label className="flex flex-col gap-1.5 text-[12.5px] font-medium text-text">
          Text
          <textarea className="field min-h-[96px] resize-y py-2" value={item.text} maxLength={TEXT_MOST} placeholder="Milk, bread, tea…" onChange={(event) => onChange({ text: cleanText(event.target.value), edited: localSeconds() })} />
        </label>
      )}
      {item.kind === 'picture' && (
        <Line title={item.file ? (item.file.split(/[\\/]/).pop() ?? item.file) : 'No photo yet'}>
          <Button size="sm" variant="secondary" icon={FolderOpen} onClick={() => void choose()}>Choose a photo</Button>
        </Line>
      )}
      {error && <p role="alert" className="text-[11.5px] text-bad">{error}</p>}
      <div><Button size="sm" variant="ghost" icon={Trash2} onClick={onRemove}>Remove card</Button></div>
    </div>
  );
}

const LOCK_SOURCES = {
  spotlight: 'Windows Spotlight changes the picture of your lock screen every day. To have cards there, choose “Picture” in the lock screen settings of Windows first. Until then nothing is changed.',
  slideshow: 'Your lock screen shows a slideshow. To have cards there, choose “Picture” in the lock screen settings of Windows first. Until then nothing is changed.',
  managed: 'Your administrator has chosen the picture of the lock screen, so no cards can be put on it.',
};

/**
 * The user's screen with the cards on it. Dragging and the arrow keys move
 * them, and the widgets take over each change at once.
 */
export function DeskEditor({ options }: { options: WidgetOptions }) {
  const apply = useWidgetsStore((s) => s.apply);
  const status = useWidgetsStore((s) => s.status);
  const [tab, setTab] = useState<Tab>('desktop');
  const [chosen, setChosen] = useState<number | null>(null);
  const [screenKey, setScreenKey] = useState('');
  const [moving, setMoving] = useState<{ index: number; box: Box } | null>(null);
  const [error, setError] = useState<string | null>(null);
  /** The card that is to go, although something is written on it. */
  const [asking, setAsking] = useState<number | null>(null);
  /** After a card is gone: which one in the row has the keyboard then. */
  const refocus = useRef<number | null>(null);
  const stage = useRef<HTMLDivElement>(null);
  const wallpaper = useWallpaper();
  const darkBehind = useDarkBehind(wallpaper.image);

  const lock = tab === 'lock';
  const screens = status?.screens ?? [];
  const main = screens.find(({ primary }) => primary) ?? screens[0];
  const screen = (lock ? main : (screens.find(({ key }) => key === screenKey) ?? main)) ?? ANY_SCREEN;
  /** How a card says that it is on this screen. */
  const own = !main || screen.key === main.key ? '' : screen.key;
  const area = areaOf(screen, lock);
  const unit = unitOf(area, screen.dpi);
  const items = options.desktopItems;
  const here = items.map((item, index) => ({ item, index })).filter(({ item }) => item.lock === lock && (lock || item.screen === own || (own === '' && item.screen === main?.key)));

  const known = useRef(new Map<number, [number, number]>());
  const boxOf = (item: DeskItem, index: number): Box => {
    const [w, h] = (item.kind === 'title' && known.current.get(index)) || sizeOf(item.kind, item.size);
    return place(item, [w * unit, h * unit], area);
  };
  const share = ({ x, y, w, h }: Box): Box => ({ x: x / screen.width, y: y / screen.height, w: w / screen.width, h: h / screen.height });
  const { pictures, failed } = useCards(options, here.map(({ item, index }) => ({ id: index, item, light: darkBehind(share(boxOf(item, index))) })));
  pictures.forEach(({ size }, index) => known.current.set(index, size));
  const cards: StageCard[] = here.map(({ item, index }) => ({ item, index, box: moving?.index === index ? moving.box : boxOf(item, index) }));

  const change = (next: DeskItem[]) => apply({ desktopItems: next });
  const update = (index: number, patch: Partial<DeskItem>) => change(items.map((item, n) => (n === index ? { ...item, ...patch } : item)));
  const remove = (index: number) => {
    refocus.current = cards.findIndex((card) => card.index === index);
    known.current.clear();
    setAsking(null);
    setChosen(null);
    change(items.filter((_, n) => n !== index));
  };
  const askToRemove = (index: number) => (items[index]?.text.trim() ? setAsking(index) : remove(index));
  useEffect(() => {
    const place = refocus.current;
    if (place === null || !stage.current) return;
    refocus.current = null;
    const left = stage.current.querySelectorAll<HTMLElement>('[data-card]');
    (left[Math.min(place, left.length - 1)] ?? stage.current).focus();
  });
  const add = (kind: DeskKind) => {
    const item = newItem(kind, lock, own);
    const [w, h] = sizeOf(kind, item.size);
    change([...items, { ...item, ...put(freePlace([w * unit, h * unit], cards.map(({ box }) => box), area), area) }]);
    setChosen(items.length);
  };

  const drag = (card: StageCard) => (event: PointerEvent<HTMLButtonElement>) => {
    if (event.button !== 0 || !stage.current) return;
    const button = event.currentTarget;
    const scale = screen.width / stage.current.getBoundingClientRect().width;
    const from = { x: event.clientX, y: event.clientY };
    const others = cards.filter(({ index }) => index !== card.index).map(({ box }) => box);
    let box: Box | null = null;
    button.setPointerCapture?.(event.pointerId);
    const move = (next: globalThis.PointerEvent) => {
      const [dx, dy] = [next.clientX - from.x, next.clientY - from.y];
      if (!box && Math.hypot(dx, dy) < SLIP) return;
      box = snap({ ...card.box, x: card.box.x + dx * scale, y: card.box.y + dy * scale }, others, area, unit);
      setMoving({ index: card.index, box });
    };
    const end = (last: globalThis.Event) => {
      button.removeEventListener('pointermove', move);
      button.removeEventListener('pointerup', end);
      button.removeEventListener('pointercancel', end);
      setMoving(null);
      if (box && last.type === 'pointerup') update(card.index, put(box, area));
    };
    button.addEventListener('pointermove', move);
    button.addEventListener('pointerup', end);
    button.addEventListener('pointercancel', end);
  };
  const key = (card: StageCard) => (event: KeyboardEvent<HTMLButtonElement>) => {
    const step = (event.shiftKey ? 1 : 12) * unit;
    const by = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[event.key];
    if (event.key === 'Delete') askToRemove(card.index);
    else if (by) update(card.index, put(inside({ ...card.box, x: card.box.x + by[0]!, y: card.box.y + by[1]! }, area), area));
    else return;
    event.preventDefault();
  };
  const arrange = async () => {
    setError(null);
    try {
      await invoke('widgets_arrange');
    } catch (failure) {
      setError(messageOf(failure));
    }
  };

  const picked = chosen !== null ? cards.find(({ index }) => index === chosen) : undefined;
  const source = status?.lockScreen;
  const offered = KINDS.filter((kind) => !lock || kind.lock);
  const personal = lock && cards.some(({ item }) => kindInfo(item.kind).personal);
  const bar = screen.height - area.y - area.h;
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <SegmentedControl label="What to arrange" options={TABS} value={tab} onChange={(next) => { setTab(next); setChosen(null); }} />
        {!lock && screens.length > 1 && (
          <SegmentedControl label="Screen" options={screens.map(({ key: value, number }) => ({ value, label: `Display ${number}` }))} value={screen.key} onChange={(next) => { setScreenKey(next); setChosen(null); }} />
        )}
        <span className="flex-1" />
        {!lock && status?.running && options.desktopOn && <Button size="sm" variant="secondary" icon={Move} onClick={() => void arrange()}>Arrange on the desktop itself</Button>}
      </div>
      {error && <Note tone="bad">{error}</Note>}
      {(lock || options.lockOn) && source && source !== 'picture' && (
        <Note tone="warn">
          <span className="flex flex-wrap items-center justify-between gap-3">
            <span className="min-w-[240px] flex-1">{LOCK_SOURCES[source]}</span>
            {source !== 'managed' && <Button size="sm" icon={ExternalLink} onClick={() => openPath('ms-settings:lockscreen')}>Lock screen settings</Button>}
          </span>
        </Note>
      )}
      {(lock || options.lockOn) && status?.trial && <Note tone="warn">While you are trying the widgets, your lock screen stays as it is. Turn them on to have cards there.</Note>}
      {personal && <Note tone="warn">Anybody who sees your locked PC can read the notes and to-dos on it.</Note>}
      <div
        ref={stage} role="group" tabIndex={-1} aria-label={lock ? 'Your lock screen' : 'Your desktop'}
        className="relative w-full select-none overflow-hidden rounded-[var(--r-md)] border border-[var(--glass-border)]"
        style={{ containerType: 'inline-size', aspectRatio: `${screen.width} / ${screen.height}`, maxWidth: `calc(74vh * ${screen.width / screen.height})`, marginInline: 'auto', background: 'var(--mesh)' }}
        onPointerDown={(event) => event.target === event.currentTarget && setChosen(null)}
      >
        <div
          className="pointer-events-none absolute inset-0 bg-cover bg-center"
          style={{ backgroundColor: wallpaper.color ?? undefined, backgroundImage: wallpaper.image ? `url("${wallpaper.image}")` : undefined }}
        />
        {lock && <WindowsClock />}
        {!lock && bar > 0 && <div className="pointer-events-none absolute inset-x-0 bottom-0" style={{ height: `${(bar / screen.height) * 100}%`, background: 'rgb(var(--widget-taskbar-rgb) / 0.55)' }} />}
        {cards.map((card) => (
          <Card
            key={card.index} card={card} picture={pictures.get(card.index)} screen={screen} unit={unit} chosen={card.index === chosen}
            onChoose={() => setChosen(card.index)} onDrag={drag(card)} onKey={key(card)} onRemove={() => askToRemove(card.index)}
          />
        ))}
        {cards.length === 0 && <p className="pointer-events-none absolute inset-x-0 bottom-[12%] mx-auto w-fit rounded-full bg-surface-2 px-4 py-1.5 text-[12.5px] text-text">No cards here yet. Add one below.</p>}
      </div>
      {failed && <p className="text-[12px] text-muted">The cards can’t be painted here now. You can still arrange them.</p>}
      {lock && <p className="text-[11.5px] text-muted">Shown here on your desktop wallpaper. On the lock screen they lie on the picture you have there.</p>}
      <div className="grid grid-cols-1 items-start gap-5 lg:grid-cols-2">
        <div>
          <h4 className="mb-2 text-[12.5px] font-medium text-text">Add a card</h4>
          <div className="flex flex-wrap gap-1.5">
            {offered.map(({ id, label, hint, icon: Icon }) => (
              <button
                key={id} type="button" title={hint} aria-label={`Add ${label}`} disabled={items.length >= MOST_CARDS} onClick={() => add(id)}
                className="inline-flex h-8 items-center gap-1.5 rounded-full border border-border px-3 text-[12.5px] font-medium text-text transition-colors hover:bg-[var(--hover)] disabled:opacity-45"
              >
                <Icon size={14} className="text-accent" aria-hidden /> {label}
              </button>
            ))}
          </div>
        </div>
        <div className="rounded-[var(--r-md)] p-3.5" style={{ background: 'var(--surface-sunken)' }}>
          {picked ? (
            <CardOptions key={picked.index} item={picked.item} town={options.town !== null} clock={options.clock} onClock={(clock) => apply({ clock })} onChange={(patch) => update(picked.index, patch)} onRemove={() => askToRemove(picked.index)} />
          ) : (
            <p className="py-3 text-center text-[12.5px] text-muted">Click a card to change its size, background and text.</p>
          )}
        </div>
      </div>
      <ConfirmDialog
        open={asking !== null}
        title={asking === null ? 'Remove this card?' : `Remove “${kindInfo(items[asking]?.kind ?? 'note').label}”?`}
        body="What is written on it goes, too. “Undo last change” brings it back until you close the app."
        confirmLabel="Remove" tone="danger"
        onCancel={() => setAsking(null)}
        onConfirm={() => asking !== null && remove(asking)}
      />
    </div>
  );
}
