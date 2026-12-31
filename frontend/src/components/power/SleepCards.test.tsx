import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import { SleepCards } from './SleepCards';

vi.mock('../../lib/bridge', () => ({ insideTauri: false, invoke: vi.fn() }));

const state = { supported: true, on: true, fileBytes: 4 * 1024 ** 3, fastStartup: true, inMenu: false };

function pc(elevated: boolean, battery = false) {
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === 'app_is_elevated') return elevated;
    if (command.startsWith('hibernation')) return state;
    if (command === 'wake_tasks') return [{ path: '\\Backup\\Nightly', name: 'Nightly', wakes: true, enabled: true }];
    if (command === 'battery_health') return battery ? [{ name: 'SMP', design: 50_000, full: 40_000, cycles: null }] : [];
    return null;
  });
}

describe('sleep and battery', () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
  });

  it('asks before hibernation goes off, and says what goes with it', async () => {
    pc(true);
    render(<SleepCards />);
    const hibernation = await screen.findByRole('switch', { name: 'Hibernation' });
    await waitFor(() => expect(hibernation).toBeEnabled());
    fireEvent.click(hibernation);
    expect(screen.getByText(/This frees 4.*Fast Startup goes off with it/)).toBeTruthy();
    expect(invoke).not.toHaveBeenCalledWith('hibernation_set', expect.anything());
    fireEvent.click(screen.getByRole('button', { name: 'Turn off' }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('hibernation_set', { on: false }));
  });

  it('keeps a task from waking the PC', async () => {
    pc(true);
    render(<SleepCards />);
    const task = await screen.findByRole('switch', { name: 'Nightly may wake the PC' });
    await waitFor(() => expect(task).toBeEnabled());
    fireEvent.click(task);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('wake_task_set', { path: '\\Backup\\Nightly', wakes: false }));
  });

  it('shows a task that is off in Windows as off, and leaves it alone', async () => {
    pc(true);
    const answer = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation(async (command, args) => (command === 'wake_tasks' ? [{ path: '\\Old', name: 'Old', wakes: true, enabled: false }] : answer(command, args)));
    render(<SleepCards />);
    const task = await screen.findByRole('switch', { name: 'Old may wake the PC' });
    await waitFor(() => expect(screen.getByRole('switch', { name: 'Hibernation' })).toBeEnabled());
    expect(task).not.toBeChecked();
    expect(task).toBeDisabled();
    expect(screen.getByText('No task can wake this PC now.')).toBeTruthy();
  });

  it('only shows without administrator rights, and a battery only where there is one', async () => {
    pc(false);
    const { unmount } = render(<SleepCards />);
    expect(await screen.findByRole('switch', { name: 'Hibernation' })).toBeDisabled();
    expect(screen.queryByText('Battery health')).toBeNull();
    unmount();
    pc(false, true);
    render(<SleepCards />);
    expect(await screen.findByText(/80 %/)).toBeTruthy();
    expect(screen.getByText(/charge cycles unknown/)).toBeTruthy();
  });
});
