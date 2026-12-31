import { fireEvent, render, screen } from '@testing-library/react';
import { beforeAll, describe, expect, it, vi } from 'vitest';

const { asked } = vi.hoisted(() => ({ asked: [] as [string, unknown][] }));
vi.mock('../lib/bridge', async () => {
  const { mockKeyboard } = await import('../lib/keyboardMocks');
  const overlay = { enabled: true, metrics: ['cpu'], layout: 'stacked', x: 100, y: 3, opacity: 35, fontSize: 'standard', fontColor: 'white', hotkey: 'Alt+W', monitors: [], followMouse: false, hideIdle: false };
  return {
    insideTauri: false,
    invoke: vi.fn(async (command: string, args?: unknown) => {
      asked.push([command, args]);
      if (command === 'overlay_get') return overlay;
      if (command === 'overlay_hotkeys') return [];
      return command.startsWith('keyboard') ? mockKeyboard(command) : null;
    }),
  };
});

const { OverlayPanel } = await import('./OverlayPanel');

describe('the panel of the overlays', () => {
  beforeAll(() => {
    window.matchMedia ??= ((query: string) => ({ matches: false, media: query, addEventListener() {}, removeEventListener() {} })) as never;
  });
  it('has a tab for the statistics and one for the keys, each with its own switch', async () => {
    render(<OverlayPanel />);
    expect(await screen.findByRole('switch', { name: 'Show the overlay' })).toBeTruthy();
    expect(screen.queryByRole('switch', { name: 'Show the keys on the screen' })).toBeNull();
    fireEvent.click(screen.getByRole('tab', { name: 'Keyboard & mouse' }));
    expect(screen.queryByRole('switch', { name: 'Show the overlay' })).toBeNull();
    fireEvent.click(await screen.findByRole('switch', { name: 'Show the keys on the screen' }));
    expect(asked.some(([command]) => command === 'keyboard_set')).toBe(true);
    for (const name of ['Size', 'X', 'Y']) expect(screen.getByRole('slider', { name })).toBeTruthy();
  });
});
