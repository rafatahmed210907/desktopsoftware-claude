import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions, WidgetStatus } from '../../types/widgets';
import { Islands } from './Islands';
import { ISLANDS } from './catalog';
import { balanced, barFit, LEAST_FIT, smaller } from './fit';

const NORMAL = { size: 'normal' as const, appsInMiddle: true, combine: false, groups: [], forms: {} };
const all = ISLANDS.map(({ id }) => id);

describe('room on the bar', () => {
  it('is enough for the first layout, and not for everything at once', () => {
    expect(barFit(WIDGET_DEFAULTS.islands, 0, NORMAL, 1920)).toEqual({ size: 1, full: false });
    // All of them, which nobody has, need a little more than a screen of 1920.
    expect(barFit(all, 6, NORMAL, 1920).full).toBe(true);
    const full = barFit(all, 6, NORMAL, 2200);
    expect(full.size).toBeGreaterThan(LEAST_FIT);
    expect(full.size).toBeLessThan(0.95);
    expect(barFit(all, 6, NORMAL, 3200).size).toBe(1);
    expect(barFit(all, 6, NORMAL, 1000)).toEqual({ size: LEAST_FIT, full: true });
    expect(barFit(all, 6, { ...NORMAL, size: 'larger' }, 2200).size).toBeLessThan(full.size);
    expect(smaller(0.89)).toBe('11%');
  });
});

describe('the apps in the middle', () => {
  it('sends what has no room on its side to the other one, like the widgets do', () => {
    const order = ['memory', 'gpu', 'disk', 'network', 'github', 'screen-time', 'wallpaper', 'pill', 'apps', 'tray', 'status', 'ai'];
    expect(balanced(order, 6, 1920 / 0.87)).toEqual(['disk', 'network', 'github', 'screen-time', 'pill', 'apps', 'tray', 'status', 'ai', 'memory', 'gpu', 'wallpaper']);
    expect(balanced(order, 6, 4000)).toEqual(order);
    expect(balanced(['apps', 'memory', 'cpu', 'disk', 'network', 'show-desktop'], 0, 1000).at(-1)).toBe('show-desktop');
  });
});

describe('switching an island on when the bar is full', () => {
  const most = all.filter((id) => id !== 'wallpaper' && id !== 'gpu' && id !== 'heat');
  const open = (options: Partial<WidgetOptions>) => {
    const shown = { ...WIDGET_DEFAULTS, ...options };
    useWidgetsStore.setState({ status: { trayIcons: 6, options: shown } as WidgetStatus, pending: {}, busy: null, error: null });
    render(<Islands options={shown} />);
  };
  const pending = () => useWidgetsStore.getState().pending;

  beforeEach(() => {
    localStorage.clear();
    vi.useFakeTimers({ shouldAdvanceTime: true });
    vi.spyOn(window.screen, 'width', 'get').mockReturnValue(1920);
  });

  it('asks first, and leaves it off if the answer is no', async () => {
    open({ islands: most });
    fireEvent.click(screen.getByRole('switch', { name: 'Show Wallpaper' }));
    expect(pending()).toEqual({});
    fireEvent.click(await screen.findByRole('button', { name: 'Leave it off' }));
    expect(pending()).toEqual({});
  });

  it('makes everything smaller once that is confirmed', async () => {
    open({ islands: most });
    fireEvent.click(screen.getByRole('switch', { name: 'Show Wallpaper' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Make everything smaller' }));
    // Where its row is: right before the button in the corner, if that is there.
    expect(pending().shrink).toBe(true);
    expect(pending().islands).toHaveLength(most.length + 1);
    expect(pending().islands?.filter((id) => id !== 'wallpaper')).toEqual(most);
  });

  it('asks nothing while there is room, or when something is switched off', () => {
    open({ islands: WIDGET_DEFAULTS.islands });
    fireEvent.click(screen.getByRole('switch', { name: 'Show Wallpaper' }));
    expect(pending().islands?.slice(-2)).toEqual(['wallpaper', 'show-desktop']);
  });

  it('leaves every row where it is, on or off', () => {
    open({ islands: WIDGET_DEFAULTS.islands });
    const names = () => screen.getAllByRole('switch').map((item) => item.getAttribute('aria-label'));
    const before = names();
    cleanup();
    open({ islands: WIDGET_DEFAULTS.islands.filter((id) => id !== 'memory' && id !== 'disk') });
    expect(names()).toEqual(before);
    cleanup();
    open({ islands: WIDGET_DEFAULTS.islands });
    expect(names()).toEqual(before);
  });

  it('takes the pill and the buttons of the clock off, and leaves their place', () => {
    open({ islands: WIDGET_DEFAULTS.islands });
    fireEvent.click(screen.getByRole('switch', { name: 'Show Pill' }));
    fireEvent.click(screen.getByRole('switch', { name: 'Show Date and time' }));
    expect(pending()).toEqual({ showPill: false, showClock: false });
  });

  it('offers to make a bar fit that is too full already', () => {
    open({ islands: all });
    fireEvent.click(screen.getByRole('button', { name: 'Make it fit' }));
    expect(pending()).toEqual({ shrink: true });
  });
});
