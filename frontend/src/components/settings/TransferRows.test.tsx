import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import { TransferRows } from './TransferRows';

vi.mock('../../lib/bridge', () => ({ insideTauri: false, invoke: vi.fn() }));

const item = (id: string, privilege: string) => ({ id, name: `Tweak ${id}`, kind: 'registry', privilege });
let opened: unknown;

describe('moving to another PC', () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      switch (command) {
        case 'debloat_list': return [item('a', 'standard'), item('b', 'elevated'), item('c', 'standard')];
        case 'debloat_status': return { active: ['c'], revertible: ['c'] };
        case 'widgets_status': return { options: { ...WIDGET_DEFAULTS, name: 'Me' } };
        case 'power_plans_list': return [{ guid: 'x', name: 'Balanced', active: true }];
        case 'app_is_elevated': return false;
        case 'transfer_open': return opened;
        case 'debloat_plan': return { planId: 'p' };
        case 'debloat_apply': return { failedCount: 0 };
        default: return null;
      }
    });
  });
  const show = () => render(<TransferRows row={({ title, children }) => <div>{title}{children}</div>} />);

  it('saves what was chosen here, without the name', async () => {
    show();
    fireEvent.click(screen.getByRole('button', { name: 'Export…' }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('transfer_save', expect.anything()));
    const [, args] = vi.mocked(invoke).mock.calls.find(([command]) => command === 'transfer_save')!;
    const { content } = args as { content: { tweaks: string[]; widgets: object; powerPlan: object } };
    expect(content.tweaks).toEqual(['c']);
    expect(content.widgets).not.toHaveProperty('name');
    expect(content.powerPlan).toEqual({ guid: 'x', name: 'Balanced' });
  });

  it('shows what would change, and changes nothing before a yes', async () => {
    opened = { name: 'my.json', content: { kind: 'desktop-utility-settings', format: 1, tweaks: ['a', 'b', 'c', 'gone'] } };
    show();
    fireEvent.click(screen.getByRole('button', { name: 'Import…' }));
    expect(await screen.findByText('Tweaks: 1 to apply')).toBeTruthy();
    expect(screen.getByText(/1 tweak already on.*1 tweak not for this version.*1 tweak needs administrator/)).toBeTruthy();
    expect(invoke).not.toHaveBeenCalledWith('debloat_apply', expect.anything());
    fireEvent.click(screen.getByRole('button', { name: 'Take over' }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('debloat_apply', { planId: 'p' }));
    expect(invoke).toHaveBeenCalledWith('debloat_plan', { ids: ['a'] });
  });

  it('refuses other files', async () => {
    opened = { name: 'other.json', content: { hello: 1 } };
    show();
    fireEvent.click(screen.getByRole('button', { name: 'Import…' }));
    await waitFor(() => expect(screen.getByRole('button', { name: 'Import…' })).toBeEnabled());
    expect(screen.queryByText('Take over these settings?')).toBeNull();
  });
});
