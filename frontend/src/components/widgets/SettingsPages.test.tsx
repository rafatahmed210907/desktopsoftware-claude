import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import { useBarEditor } from '../../stores/barEditor';
import { useControlLevel } from '../../stores/controlLevel';
import { useUiStore } from '../../stores/uiStore';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions, WidgetStatus } from '../../types/widgets';
import { SETTING_PAGES } from './settings';
import * as pages from './SettingsPages';

vi.mock('../../lib/bridge', () => ({ invoke: vi.fn(), insideTauri: false, bridgeAvailable: true }));
const call = vi.mocked(invoke);

const base: WidgetStatus = {
  support: 'full', windowsBuild: 26100, hasBattery: false, available: true, smoothVersion: '0.6.0',
  running: false, trial: false, transparency: true, taskbarHidden: false, startWithWindows: false, trayIcons: 0, screens: [], optionsError: null, options: WIDGET_DEFAULTS,
};
const PAGES = {
  widgetBar: pages.WidgetBarPage, widgetLook: pages.WidgetLookPage, widgetWindows: pages.WidgetWindowsPage, widgetPanels: pages.WidgetPanelsPage,
  widgetDesktop: pages.WidgetDesktopPage, widgetNotch: pages.WidgetNotchPage, widgetAlerts: pages.WidgetAlertsPage, widgetKeys: pages.WidgetKeysPage, widgetAccounts: pages.WidgetAccountsPage,
};

function open(view: keyof typeof PAGES, options: Partial<WidgetOptions> = {}, change: Partial<WidgetStatus> = {}) {
  const status = { ...base, ...change, options: { ...WIDGET_DEFAULTS, ...options } };
  call.mockImplementation(async (command) => {
    if (command === 'window_wallpaper') return { image: null, color: null };
    if (command === 'widgets_render') throw new Error('not in this test');
    if (command === 'widgets_cards') throw new Error('not in this test');
    if (command === 'widgets_programs') return [{ file: 'discord.exe', name: 'Discord', running: true }];
    if (command === 'widgets_windows_apps') return [{ file: 'mspaint.exe', name: 'Paint', running: false }];
    return status;
  });
  useWidgetsStore.setState({ status, pending: {}, busy: null, error: null, steps: [] });
  const Page = PAGES[view];
  render(<Page />);
}
const pending = () => useWidgetsStore.getState().pending;

describe('the pages of Advanced control', () => {
  beforeEach(() => {
    window.matchMedia ??= vi.fn().mockReturnValue({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() });
    localStorage.clear();
    useControlLevel.setState({ level: 'minimal' });
  });

  it('show every option there is, and belong to Advanced control', () => {
    for (const { view, groups } of SETTING_PAGES) {
      open(view as keyof typeof PAGES, { hiddenApps: ['x.exe'], muted: ['y.exe'] });
      for (const group of groups) {
        expect(screen.getByRole('heading', { name: group.title })).toBeInTheDocument();
        // The widgets on the bar are named one by one.
        for (const { title, control } of group.settings) if (control.kind !== 'own' || control.id !== 'islands') expect(screen.getAllByText(title).length, title).toBeGreaterThan(0);
      }
      expect(useControlLevel.getState().level).toBe('advanced');
      cleanup();
    }
  });

  it('say why an option has no effect, and fix it with one click', () => {
    open('widgetBar', { hide: 'always' });
    expect(screen.getByRole('switch', { name: 'Keep space for the bar', hidden: true })).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Never hide it' }));
    expect(pending()).toEqual({ hide: 'never' });
    expect(screen.getByRole('switch', { name: 'Keep space for the bar' })).toBeEnabled();
    cleanup();
    open('widgetLook', { shadow: false });
    expect(screen.getByText('The shadow is off.')).toBeInTheDocument();
    expect(screen.getByRole('slider', { name: 'Strength of the shadow', hidden: true })).toBeDisabled();
  });

  it('let the window switcher be chosen by its picture', () => {
    open('widgetDesktop');
    const reflections = () => screen.getByRole('switch', { name: 'Reflections on the floor', hidden: true });
    expect(screen.getByRole('radio', { name: 'Grid' })).toBeChecked();
    expect(reflections()).toBeDisabled();
    const size = () => screen.getByRole('slider', { name: 'Size of the windows', hidden: true });
    expect(size()).toBeDisabled();
    fireEvent.click(screen.getByRole('radio', { name: 'Cover flow' }));
    expect(pending()).toEqual({ switcherStyle: 'cover' });
    expect(reflections()).toBeEnabled();
    expect(size()).toBeEnabled();
    expect(size()).toHaveValue('1');
    cleanup();
    open('widgetDesktop', { altTab: false });
    fireEvent.click(screen.getByRole('button', { name: 'Use this one' }));
    expect(pending()).toEqual({ altTab: true });
  });

  it('choose what the motion island shows, and try it only while the widgets run', () => {
    open('widgetNotch');
    const music = () => screen.getByRole('switch', { name: 'Show in the motion island: Music', hidden: true });
    // All of it is shown once the island is on.
    expect(music()).toBeChecked();
    expect(music().closest('[inert]')).not.toBeNull();
    expect(screen.getByRole('button', { name: 'Show a call' })).toBeDisabled();
    cleanup();
    open('widgetNotch', { notchOn: true, notchShow: ['volume', 'calls'] }, { running: true });
    fireEvent.click(music());
    expect(pending()).toEqual({ notchShow: ['calls', 'music', 'volume'] });
    fireEvent.click(screen.getByRole('button', { name: 'Show a call' }));
    expect(call).toHaveBeenCalledWith('widgets_try_island', { what: 'call' });
  });

  it('add a browser to the download ring only if its progress can be read', async () => {
    const view = SETTING_PAGES.find(({ groups }) => groups.some((group) => group.settings.some(({ control }) => control.kind === 'own' && control.id === 'downloadsOwn')))?.view as keyof typeof PAGES;
    open(view);
    call.mockResolvedValueOnce({ path: 'C:\\Tools\\notes.exe', follows: false });
    fireEvent.click(screen.getByRole('button', { name: 'Add a browser' }));
    expect(await screen.findByText(/notes\.exe doesn’t tell other programs/)).toBeInTheDocument();
    expect(pending()).toEqual({});
    const path = 'C:\\Vivaldi\\Application\\vivaldi.exe';
    call.mockResolvedValueOnce({ path, follows: true });
    fireEvent.click(screen.getByRole('button', { name: 'Add a browser' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Remove vivaldi.exe' }));
    expect(pending().downloadsOwn).toEqual([]);
    expect(pending().downloadsRing).toBe(true);
  });

  it('choose whose music is shown', () => {
    open('widgetPanels', { players: ['MSEdge|Microsoft Edge', 'Spotify.exe|Spotify', 'odd'], playersOff: ['MSEdge'] });
    expect(screen.getByRole('switch', { name: 'Music from Microsoft Edge' })).not.toBeChecked();
    expect(screen.getByRole('switch', { name: 'Music from odd' })).toBeChecked();
    fireEvent.click(screen.getByRole('switch', { name: 'Music from Spotify' }));
    expect(pending()).toEqual({ playersOff: ['MSEdge', 'Spotify.exe'] });
  });

  it('leave a website out of the music', () => {
    open('widgetPanels', { sitesOff: ['vimeo.com'] });
    const field = screen.getByRole('textbox', { name: 'Websites that are left out' });
    const add = (text: string) => {
      fireEvent.change(field, { target: { value: text } });
      fireEvent.keyDown(field, { key: 'Enter' });
    };
    add('no website');
    expect(screen.getByRole('alert')).toHaveTextContent('That is not the address of a website.');
    expect(pending()).toEqual({});
    add('https://www.youtube.com/watch?v=abc');
    expect(pending()).toEqual({ sitesOff: ['vimeo.com', 'youtube.com'] });
  });

  it('leave parts of the motion island out', () => {
    open('widgetNotch', { notchOn: true, notchWithout: ['today'] });
    expect(screen.getByRole('switch', { name: 'Tab for today' })).not.toBeChecked();
    const bars = screen.getByRole('switch', { name: 'Moving bars beside the song' });
    expect(bars).toBeChecked();
    fireEvent.click(bars);
    expect(pending()).toEqual({ notchWithout: ['bars', 'today'] });
  });

  it('take one option or the page back to default', async () => {
    open('widgetLook', { size: 'large', motion: 'calm' });
    fireEvent.click(screen.getByRole('button', { name: 'Back to default: Size of everything' }));
    expect(pending()).toEqual({ size: 'normal' });
    useUiStore.setState({ view: 'widgetLook' });
    fireEvent.click(screen.getByRole('button', { name: 'Reset to default' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Reset this page' }));
    expect(pending()).toEqual({ size: 'normal', motion: 'springy' });
    expect(screen.getByRole('button', { name: 'Reset to default' })).toBeDisabled();
  });

  it('keep the switches for glass as they are when Windows allows none, and say so', async () => {
    open('widgetWindows', { glassApps: ['explorer'] }, { transparency: false });
    const explorer = screen.getByRole('switch', { name: 'Glass for File Explorer', hidden: true });
    expect(explorer).toBeChecked();
    expect(explorer).toBeDisabled();
    // Once, above all of them.
    expect(screen.getAllByText(/Transparency effects are off in Windows/)).toHaveLength(1);
  });

  it('say when the list of apps could not be read', async () => {
    open('widgetWindows');
    expect(await screen.findByRole('switch', { name: 'Glass for Discord' })).toBeChecked();
    cleanup();
    call.mockRejectedValue(new Error('no'));
    const { WidgetWindowsPage } = pages;
    render(<WidgetWindowsPage />);
    expect((await screen.findAllByText('The list of apps could not be read.')).length).toBeGreaterThan(0);
  });

  it('move only what can move on the bar', () => {
    open('widgetBar');
    const bar = screen.getByRole('list', { name: 'Widgets on the bar' });
    // The button for the desktop keeps its corner, so nothing goes past it.
    expect(within(bar).getByRole('button', { name: 'Move Steam right' })).toBeDisabled();
    expect(within(bar).getByRole('button', { name: 'Move Disks left' })).toBeDisabled();
    fireEvent.click(within(bar).getByRole('button', { name: 'Move Disks right' }));
    expect(pending().islands?.slice(0, 2)).toEqual(['memory', 'disk']);
  });

  it('change the look of one widget, and nothing on the desktop before Save', async () => {
    Element.prototype.scrollIntoView = vi.fn();
    open('widgetBar');
    fireEvent.click(screen.getByRole('button', { name: 'Change the look of Apps' }));
    const slide = (name: string, value: number) => fireEvent.change(screen.getByRole('slider', { name }), { target: { value: String(value) } });
    slide('Spacing', 8);
    slide('Corner radius', 0.4);
    expect(pending().forms).toBeUndefined();
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    expect(pending().forms).toEqual({ apps: { scale: 1, padding: 0, spacing: 8, corners: 0.4 } });
    expect(screen.queryByRole('button', { name: 'Save' })).toBeNull();
    slide('Spacing', 2);
    fireEvent.click(screen.getByRole('button', { name: 'Discard' }));
    expect(screen.getByRole('slider', { name: 'Spacing' })).toHaveValue('8');
    // Another widget has sliders of its own.
    fireEvent.click(screen.getByRole('button', { name: 'Change the look of Memory' }));
    expect(screen.getByRole('slider', { name: 'Spacing' })).toHaveValue('0');
    useBarEditor.setState({ chosen: null, draft: null });
  });
});
