import { useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { useSystemDark } from '../../lib/appearance';
import { dropPicture, pictureUrl } from '../../lib/pictures';
import type { WidgetOptions } from '../../types/widgets';
import { formOf } from './forms';
import { useWallpaper } from './useWallpaper';

type Box = [x: number, y: number, width: number, height: number];

/** One widget as the program painted it, in the pixels of a 1920 × 1080 screen. */
export interface Layer {
  file: string;
  at: Box;
  radius: number;
  sprites: { key: string; at: Box; file: string }[];
  /** Where a bar widget can have more room between two things, and which share of it. */
  cuts?: [x: number, share: number][];
  /** Its buttons; used to find the parts of the picture. */
  spots: { name: string; at: Box }[];
}

type Rgba = [number, number, number, number];

export interface Rendering {
  layers: Record<string, Layer> & { palette: Record<'accent' | 'text' | 'dim' | 'rim' | 'top' | 'bottom', Rgba> };
  /** Addresses by file name. */
  images: Record<string, string>;
}

const cache = new Map<string, Promise<Rendering>>();
/** So many looks are kept, to go back to at once. No page shows more than two. */
const LOOKS = 4;

async function painted(dark: boolean, accent: string, clock: WidgetOptions['clock']): Promise<Rendering> {
  const { layers, images } = await invoke<Rendering>('widgets_render', { dark, accent, clock });
  return { layers, images: Object.fromEntries(Object.entries(images).map(([name, image]) => [name, pictureUrl(image)])) };
}

function forget(key: string) {
  const old = cache.get(key);
  cache.delete(key);
  void old?.then(({ images }) => Object.values(images).forEach(dropPicture)).catch(() => undefined);
}

function render(dark: boolean, accent: string, clock: WidgetOptions['clock']): Promise<Rendering> {
  const key = `${dark} ${accent} ${clock}`;
  let drawn = cache.get(key);
  if (!drawn) {
    drawn = painted(dark, accent, clock);
    cache.set(key, drawn);
    [...cache.keys()].slice(0, -LOOKS).forEach(forget);
    drawn.catch(() => cache.delete(key));
  }
  return drawn;
}

/** The colours the widgets have with these options. */
export function useLook(options: WidgetOptions): { dark: boolean; accent: string; ready: boolean } {
  const systemDark = useSystemDark();
  const wallpaper = useWallpaper();
  return {
    dark: options.theme === 'auto' ? systemDark : options.theme === 'dark',
    accent: options.accent || wallpaper.accent || 'windows',
    ready: options.accent !== '' || wallpaper.ready,
  };
}

/**
 * The widgets in the chosen theme and accent, painted by the program itself.
 * While a new look is painted (about two seconds) the last one stays.
 */
export function useRendering(options: WidgetOptions): { rendering: Rendering | null; failed: boolean } {
  const [state, setState] = useState<{ rendering: Rendering | null; failed: boolean }>({ rendering: null, failed: false });
  const { dark, accent, ready } = useLook(options);
  useEffect(() => {
    if (!ready) return;
    let cancelled = false;
    render(dark, accent, options.clock)
      .then((rendering) => {
        if (!cancelled) setState({ rendering, failed: false });
      })
      .catch(() => {
        if (!cancelled) setState((last) => ({ ...last, failed: true }));
      });
    return () => {
      cancelled = true;
    };
  }, [ready, dark, accent, options.clock]);
  return state;
}

export function css([r, g, b, a]: Rgba): string {
  return `rgb(${Math.round(r * 255)} ${Math.round(g * 255)} ${Math.round(b * 255)} / ${a.toFixed(3)})`;
}

/** Horizontal bands of a picture: from `y`, `height` tall. */
export interface Band {
  view: string;
  y: number;
  height: number;
}

const TABS = [
  ['stash', 'home', 'Stash'],
  ['notifications', 'notes', 'Notifications'],
  ['todo', 'month', 'To do'],
] as const;

/**
 * What the pill opens: without the calendar and the notifications while the
 * clock has those. The same rule as in the widgets (`State::day`).
 */
export function behindThePill<T extends WidgetOptions>(options: T): T {
  const { showPill, onePanel, showClock, music, timer, stash, todo, calendar, notifications } = options;
  const shared = showPill && !onePanel && showClock && (music || timer || stash || todo) && (calendar || notifications);
  return shared ? { ...options, calendar: false, notifications: false } : options;
}

/**
 * The parts of the home panel that are switched on, cut out of the painted
 * one at the places its buttons give away. `tabs` is set when not all three
 * lists are on, so the strip above them has to be drawn, before band `at`.
 */
export function homeBands(layers: Rendering['layers'], all: WidgetOptions): { bands: Band[]; tabs: { labels: string[]; at: number } | null } | null {
  const options = behindThePill(all);
  const home = layers.home;
  const spot = (name: string) => home?.spots.find((item) => item.name.startsWith(name))?.at;
  const [player, timer, stash, week] = [spot('Another player'), spot('Set a timer'), spot('Stash'), spot('Later')];
  if (!home || !player || !timer || !stash || !week) return null;
  const music = player[1] - 12;
  const clock = timer[1] - 9;
  const strip = stash[1] - 3;
  const list = stash[1] + stash[3] + 3;
  const calendar = week[1] - 8;
  const end = home.at[3];
  const bands: Band[] = [{ view: 'home', y: 0, height: music }];
  if (options.music) bands.push({ view: 'home', y: music, height: clock - music });
  if (options.timer) bands.push({ view: 'home', y: clock, height: strip - clock });
  const on = TABS.filter(([key]) => options[key]);
  const first = on[0];
  const at = bands.length;
  if (first) {
    if (on.length === TABS.length) bands.push({ view: 'home', y: strip, height: list - strip });
    bands.push({ view: first[1], y: list, height: calendar - list });
  }
  if (options.calendar) bands.push({ view: 'home', y: calendar, height: end - calendar });
  return { bands, tabs: on.length > 0 && on.length < TABS.length ? { labels: on.map(([, , label]) => label), at } : null };
}

/** `n` pixels of the painted screen. `--u` is set by whoever shows it. */
export const u = (n: number) => `calc(var(--u) * ${n})`;

/** The picture of an island, for those the program has painted. In the program the search button is called `Find`. */
export function islandLayer(rendering: Rendering, id: string): Layer | undefined {
  return rendering.layers[`bar/${id === 'search' ? 'find' : id.replace('-', '')}`];
}

/** What stands beside the Start button in the picture. */
const APPS_SHOWN = 4;
const isIcon = ({ key }: { key: string }) => !key.startsWith('dot:') && !key.startsWith('line:');
export const iconsOf = (layer: Layer) => layer.sprites.filter(isIcon);

/** Width of the painted bar with these islands, each in its form. */
export function barWidth(rendering: Rendering, islands: string[], forms: WidgetOptions['forms']): number {
  return islands.reduce((sum, id) => {
    const { scale, padding, spacing } = formOf(forms, id);
    const layer = islandLayer(rendering, id);
    const places = id === 'apps' ? (layer ? iconsOf(layer).length - 1 : APPS_SHOWN) : (layer?.cuts ?? []).reduce((all, [, share]) => all + share, 0);
    return sum + ((layer?.at[2] ?? 46) + 2 * padding + places * spacing) * scale + 8;
  }, 0);
}
