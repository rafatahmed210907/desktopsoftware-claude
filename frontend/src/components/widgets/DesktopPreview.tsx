import { valueSaid } from '../../lang/say';
import { ImageOff } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import type { CSSProperties } from 'react';
import { cn } from '../../lib/cn';
import { springSoft } from '../../lib/motion';
import { bySide } from './sides';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { IslandPicture, RealGlass, RealPanel } from './RealWidgets';
import { islandInfo, isShown } from './catalog';
import { appsInMiddle, balanced, SIZE } from './fit';
import { gathered, runs, together } from './groups';
import { formOf, radiusOf } from './forms';
import { barWidth, css, islandLayer, u, useRendering } from './rendering';
import type { Rendering } from './rendering';
import { useWallpaper } from './useWallpaper';

/** The panels that open from the bar, and their widths together. */
const PANELS = ['quick', 'home', 'start'];
const PANELS_WIDTH = 1640;

/** Size of a painted pixel, in % of the preview's width; 0.052 is life size. */
function pixelSize(rendering: Rendering, options: WidgetOptions, order: string[], panels: boolean): number {
  const wanted = (panels ? 0.97 : 1.25) * SIZE[options.size];
  const apps = order.indexOf('apps');
  const width = (islands: string[]) => barWidth(rendering, islands, options.forms);
  const bar = options.appsInMiddle && apps >= 0 ? width(['apps']) + 2 * Math.max(width(order.slice(0, apps)), width(order.slice(apps + 1))) : width(order);
  const room = 1860 / Math.max(bar, panels ? PANELS_WIDTH : 0);
  return (Math.min(wanted, room) * 100) / 1920;
}

/** The islands as they are shown on this screen. */
function useOrder(options: WidgetOptions): string[] {
  const tray = useWidgetsStore((s) => s.status?.trayIcons ?? 0);
  // Without icons the tray takes no room. Downloads and a voice chat are shown as they are while there is one.
  const islands = gathered(options.islands, options).filter((id) => (id !== 'tray' || tray > 0) && isShown(id, options));
  return options.appsInMiddle ? balanced(islands, { tray, forms: options.forms }, window.screen.width / SIZE[options.size], together(options)) : islands;
}

function Painted({ id, options, rendering }: { id: string; options: WidgetOptions; rendering: Rendering }) {
  const { icon: Icon } = islandInfo(id);
  return islandLayer(rendering, id) ? (
    <IslandPicture rendering={rendering} options={options} id={id} />
  ) : (
    <span style={{ display: 'grid', placeItems: 'center', height: u(40), width: u(46), color: css(rendering.layers.palette.text) }}>
      <Icon size={u(18)} aria-hidden />
    </span>
  );
}

/** Which widget is being changed, and how to choose another one. */
interface Choosing {
  chosen?: string | null | undefined;
  onChoose?: ((id: string) => void) | undefined;
}

/** A widget in its size. Everything in it is measured in `--u`, so that is what grows. */
function Section({ id, options, rendering, corners, chosen, onChoose }: { id: string; options: WidgetOptions; rendering: Rendering; corners: number } & Choosing) {
  const { scale } = formOf(options.forms, id);
  const painted = <Painted id={id} options={options} rendering={rendering} />;
  const sized = scale === 1 ? painted : <div style={{ '--v': `calc(var(--u) * ${scale})` } as CSSProperties}><div style={{ '--u': 'var(--v)' } as CSSProperties}>{painted}</div></div>;
  if (!onChoose) return sized;
  return (
    <button type="button" className={cn('bar-choice', chosen === id && 'bar-choice-on')} style={{ borderRadius: u(corners) }} aria-pressed={chosen === id} title={islandInfo(id).label} aria-label={`Change ${islandInfo(id).label}`} onClick={() => onChoose(id)}>
      {sized}
    </button>
  );
}

/** The glass of one pill, with its sections side by side if it has more than one. */
export function IslandPill({ ids, options, rendering, ...choosing }: { ids: string[]; options: WidgetOptions; rendering: Rendering } & Choosing) {
  const radius = radiusOf(options.forms, ids, (id) => islandLayer(rendering, id)?.at[3] ?? 40);
  return (
    <RealGlass rendering={rendering} options={options} radius={radius}>
      <div style={{ display: 'flex', alignItems: 'center', gap: u(2) }}>
        {ids.map((id) => <Section key={id} id={id} options={options} rendering={rendering} corners={radius} {...choosing} />)}
      </div>
    </RealGlass>
  );
}

function Island(props: { ids: string[]; options: WidgetOptions; rendering: Rendering } & Choosing) {
  return (
    <motion.div layout transition={springSoft} initial={{ opacity: 0, scale: 0.7 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.7 }}>
      <IslandPill {...props} />
    </motion.div>
  );
}

/** The islands in a row, or with the apps in the middle and the others growing away from them. */
function Islands({ options, order, rendering, ...choosing }: { options: WidgetOptions; order: string[]; rendering: Rendering } & Choosing) {
  const tray = useWidgetsStore((s) => s.status?.trayIcons ?? 0);
  // The last place of the button for the desktop is the corner of the screen, but not where all of it is one row.
  const corner = order.at(-1) === 'show-desktop' && (options.appsInMiddle || options.atEdges);
  const islands = corner ? order.slice(0, -1) : order;
  // The pill with the apps in it stands in the middle as a whole.
  const one = together(options);
  // At the edges the greeting stays with the apps if it stands beside them.
  const beside = options.atEdges && Math.abs(islands.indexOf('pill') - islands.indexOf('apps')) === 1;
  const middle = islands.filter((id) => id === 'apps' || one(id, 'apps') || (beside && id === 'pill'));
  const centred = options.atEdges || appsInMiddle(islands, { tray, forms: options.forms }, window.screen.width / SIZE[options.size], one);
  const apps = centred ? islands.indexOf(middle[0] ?? 'apps') : -1;
  const show = (ids: string[]) => (
    <AnimatePresence initial={false} mode="popLayout">
      {runs(ids, options).map((all) => (
        <Island key={all[0]} ids={all} options={options} rendering={rendering} {...choosing} />
      ))}
    </AnimatePresence>
  );
  const button = corner && <div className="absolute" style={{ right: u(10) }}>{show(['show-desktop'])}</div>;
  const chosen = bySide(islands, options);
  if (!chosen && ((!options.appsInMiddle && !options.atEdges) || apps < 0)) return <>{show(islands)}{button}</>;
  const side = (justifyContent: string): CSSProperties => ({ display: 'flex', alignItems: 'center', flex: '1 1 0', gap: u(8), justifyContent });
  return (
    <>
      <div style={{ ...side(options.atEdges ? 'flex-start' : 'flex-end'), paddingLeft: u(8) }}>{show(chosen?.left ?? islands.slice(0, apps))}</div>
      {show(chosen?.middle ?? middle)}
      <div style={{ ...side(options.atEdges ? 'flex-end' : 'flex-start'), paddingRight: u(options.atEdges && corner ? 64 : 8) }}>{show(chosen?.right ?? islands.slice(apps + middle.length))}</div>
      {button}
    </>
  );
}

function Desktop({ rendering, options, panels, ...choosing }: { rendering: Rendering; options: WidgetOptions; panels: boolean } & Choosing) {
  const top = options.edge === 'top';
  const order = useOrder(options);
  const hidden = options.hide === 'always';
  return (
    <div
      className="absolute inset-0 flex"
      style={{ '--u': `${pixelSize(rendering, options, order, panels)}cqw`, flexDirection: top ? 'column-reverse' : 'column' } as CSSProperties}
    >
      <div className="flex min-h-0 flex-1 justify-center" style={{ alignItems: top ? 'flex-start' : 'flex-end', gap: u(48), padding: u(10) }}>
        {panels &&
          PANELS.filter((name) => name !== 'start' || options.winKey).map((name) => <RealPanel key={name} name={name} rendering={rendering} options={options} />)}
      </div>
      <div
        className="relative flex items-center justify-center transition-[opacity,transform] duration-300"
        // A bar that hides peeks over the edge.
        style={{ gap: u(8), padding: `${u(options.barSpace)} 0`, opacity: hidden ? 0.45 : 1, transform: hidden ? `translateY(${top ? '-55%' : '55%'})` : undefined }}
      >
        {options.barGlass === 'always' && (
          <RealGlass rendering={rendering} options={{ ...options, shadow: false }} radius={0} style={{ position: 'absolute', inset: 0, opacity: options.barGlassStrength, borderWidth: top ? '0 0 1px' : '1px 0 0' }}>
            {options.barColour.startsWith('#') ? <span className="absolute inset-0" style={{ background: options.barColour, opacity: options.barColourStrength }} aria-hidden /> : null}
          </RealGlass>
        )}
        <Islands options={options} order={order} rendering={rendering} {...choosing} />
      </div>
      {!options.replaceTaskbar && !top && <WindowsTaskbar />}
    </div>
  );
}

/**
 * A small desktop with the chosen look: your wallpaper, the islands in their
 * order and the panels that open from them, painted by the widgets program.
 */
export function DesktopPreview({ options, panels = true, ...choosing }: { options: WidgetOptions; panels?: boolean } & Choosing) {
  const wallpaper = useWallpaper();
  const { rendering, failed } = useRendering(options);
  return (
    <div
      // With widgets to choose it is no mere picture.
      role={choosing.onChoose ? 'group' : 'img'}
      aria-label={`Preview of the desktop with the bar at the ${valueSaid(options.edge)}`}
      aria-busy={!rendering && !failed}
      className={cn('relative w-full select-none overflow-hidden rounded-[16px] border border-[var(--glass-border)]', panels ? 'aspect-video' : 'aspect-[16/2.6]')}
      style={{ containerType: 'inline-size', background: 'var(--mesh)' }}
    >
      {(wallpaper.image || wallpaper.color) && (
        <div
          className="absolute inset-0 bg-cover bg-center"
          style={{ backgroundColor: wallpaper.color ?? undefined, backgroundImage: wallpaper.image ? `url("${wallpaper.image}")` : undefined }}
        />
      )}
      {rendering && <Desktop rendering={rendering} options={options} panels={panels} {...choosing} />}
      {failed && !rendering && (
        <p className="absolute inset-0 grid place-content-center justify-items-center gap-2 text-[12.5px] text-muted">
          <ImageOff size={18} aria-hidden />
          The preview can’t be shown. The widgets still work.
        </p>
      )}
    </div>
  );
}

/** The ordinary taskbar, when the bar doesn't take its place. */
function WindowsTaskbar() {
  return (
    <div className="flex items-center justify-center" style={{ height: u(44), gap: u(16), background: 'rgb(var(--widget-taskbar-rgb) / 0.9)' }}>
      {Array.from({ length: 6 }, (_, index) => (
        <span key={index} style={{ width: u(24), height: u(24), borderRadius: u(5), background: 'var(--widget-taskbar-icon)' }} />
      ))}
    </div>
  );
}
