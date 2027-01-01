import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { mockKeyboard } from '../../lib/keyboardMocks';
import { mockEmit } from '../../lib/events';
import { KEYBOARD_INPUT_EVENT, type KeyboardSettings } from '../../keyboard/types';
import { KeyboardPage } from './KeyboardPage';

const calls: [string, Record<string, unknown> | undefined][] = [];
let saved: KeyboardSettings;

vi.mock('../../lib/bridge', () => ({
  insideTauri: false,
  invoke: vi.fn(async (command: string, args?: Record<string, unknown>) => {
    calls.push([command, args]);
    if (command === 'keyboard_set') saved = (args as { settings: KeyboardSettings }).settings;
    if (command === 'keyboard_labels') return { 17: 'Z' };
    if (command === 'keyboard_watch' || command === 'keyboard_preview' || command === 'keyboard_state') return null;
    if (command === 'keyboard_monitors' || command === 'keyboard_voice') return mockKeyboard(command);
    return saved;
  }),
}));
// The event bus of the browser preview stands in for the shell's events.
vi.mock('../../lib/events', async () => {
  const bus = new Map<string, Set<(payload: unknown) => void>>();
  return {
    WATCHED_EVENT: 'metrics://watched',
    mockEmit: (event: string, payload: unknown) => bus.get(event)?.forEach((handler) => handler(payload)),
    onBackendEvent: async (event: string, handler: (payload: unknown) => void) => {
      const set = bus.get(event) ?? new Set();
      set.add(handler);
      bus.set(event, set);
      return () => set.delete(handler);
    },
  };
});

const key = (scan: number) => document.querySelector(`.kb-overlay [data-key="${scan}"]`)!;

describe('Keyboard page', () => {
  beforeEach(() => {
    calls.length = 0;
    saved = mockKeyboard('keyboard_get') as KeyboardSettings;
  });

  it('is off to begin with, and adds and removes keys', async () => {
    render(<KeyboardPage />);
    expect(await screen.findByRole('switch', { name: 'Show the keys on the screen' })).not.toBeChecked();
    // The letter of the layout, not the US one.
    // Looked up directly: searching 100 keys by role is slow on a busy machine.
    const second = document.querySelector('[data-scan="17"]')!;
    expect(second).toHaveAttribute('aria-label', 'Z (W)');
    expect(second).toHaveAttribute('aria-pressed', 'true');
    fireEvent.click(second);
    expect(second).toHaveAttribute('aria-pressed', 'false');
    expect(saved.keys).not.toContain(17);
    fireEvent.click(screen.getByTitle('F5'));
    expect(saved.keys).toContain(0x3f);
    fireEvent.click(screen.getByText('Press a key to add it'));
    fireEvent.keyDown(window, { code: 'ArrowUp' });
    expect(saved.keys).toContain(0xe048);
    fireEvent.click(screen.getByText('Arrows'));
    expect(saved.keys).toHaveLength(4);
  });

  it('lights a pressed key, and a quick tap stays long enough to be seen', async () => {
    const view = render(<KeyboardPage />);
    await screen.findByRole('switch', { name: 'Show the mouse' });
    expect(calls).toContainEqual(['keyboard_watch', { active: true }]);
    // Until the keys listen.
    await waitFor(() => {
      act(() => mockEmit(KEYBOARD_INPUT_EVENT, { down: [0x20], tapped: [] }));
      expect(key(0x20)).toHaveAttribute('data-down', 'true');
    });
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    act(() => mockEmit(KEYBOARD_INPUT_EVENT, { down: [0x1e], tapped: [0x1e] }));
    expect(key(0x1e)).toHaveAttribute('data-down', 'true');
    expect(key(0x1f)).toHaveAttribute('data-down', 'false');
    // Pressed and released before anything could be drawn.
    act(() => mockEmit(KEYBOARD_INPUT_EVENT, { down: [], tapped: [0xf004] }));
    expect(key(0xf004)).toHaveAttribute('data-down', 'true');
    act(() => vi.advanceTimersByTime(100));
    expect(key(0xf004)).toHaveAttribute('data-down', 'false');
    expect(key(0x1e)).toHaveAttribute('data-down', 'false');
    vi.useRealTimers();
    view.unmount();
    expect(calls.at(-1)).toEqual(['keyboard_watch', { active: false }]);
  });

  it('moves with the arrow keys in the preview', async () => {
    render(<KeyboardPage />);
    fireEvent.keyDown(await screen.findByRole('group', { name: /Keys on the screen/ }), { key: 'ArrowRight' });
    expect(saved).toMatchObject({ x: 3, y: 96 });
  });

  it('shows a slider at once and saves it on release', async () => {
    render(<KeyboardPage />);
    const size = await screen.findByRole('slider', { name: 'Size' });
    calls.length = 0;
    fireEvent.change(size, { target: { value: '150' } });
    fireEvent.change(size, { target: { value: '180' } });
    await waitFor(() => expect(calls.some(([command]) => command === 'keyboard_preview')).toBe(true));
    expect(calls.some(([command]) => command === 'keyboard_set')).toBe(false);
    fireEvent.pointerUp(size);
    expect(saved.size).toBe(180);
    fireEvent.change(screen.getByRole('slider', { name: 'Y' }), { target: { value: '10' } });
    fireEvent.keyUp(screen.getByRole('slider', { name: 'Y' }));
    expect(saved.y).toBe(10);
  });

  it('sizes and places the mouse on its own, and picks monitors', async () => {
    render(<KeyboardPage />);
    fireEvent.click(await screen.findByRole('switch', { name: 'Same size for both' }));
    expect(saved).toMatchObject({ sameSize: false, mouseSize: 100 });
    expect(screen.getByRole('slider', { name: 'Mouse size' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('switch', { name: 'Move them separately' }));
    expect(saved.separate).toBe(true);
    expect(screen.getByRole('slider', { name: 'Mouse X' })).toBeInTheDocument();
    fireEvent.click(await screen.findByRole('checkbox', { name: 'Display 2: VG27AQ' }));
    expect(saved.monitors).toEqual(['DISPLAY#MAIN', 'DISPLAY#SIDE']);
    fireEvent.click(screen.getByRole('switch', { name: 'Follow the mouse' }));
    expect(saved.followMouse).toBe(true);
  });

  it('keeps a lock key lit while it is on', async () => {
    render(<KeyboardPage />);
    await screen.findByRole('switch', { name: 'Show the mouse' });
    await waitFor(() => {
      act(() => mockEmit(KEYBOARD_INPUT_EVENT, { down: [], tapped: [], on: [0x3a] }));
      expect(key(0x3a)).toHaveAttribute('data-on', 'true');
    });
    expect(key(0x3a)).toHaveAttribute('data-down', 'false');
    act(() => mockEmit(KEYBOARD_INPUT_EVENT, { down: [], tapped: [], on: [] }));
    expect(key(0x3a)).toHaveAttribute('data-on', 'false');
  });
});

describe('Voice dot', () => {
  it('is on to begin with and can be switched off', async () => {
    saved = mockKeyboard('keyboard_get') as KeyboardSettings;
    render(<KeyboardPage />);
    const toggle = await screen.findByRole('switch', { name: 'Voice dot' });
    expect(toggle).toBeChecked();
    expect(document.querySelectorAll('.kb-voice').length).toBeGreaterThan(0);
    fireEvent.click(toggle);
    expect(saved.voiceDot).toBe(false);
    expect(document.querySelectorAll('.kb-voice')).toHaveLength(0);
  });
});
