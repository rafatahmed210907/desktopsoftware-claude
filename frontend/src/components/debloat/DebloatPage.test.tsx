import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import { DebloatPage } from './DebloatPage';

vi.mock('../../lib/bridge', () => ({ invoke: vi.fn() }));

describe('DebloatPage', () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockImplementation(async (command: string, args?: Record<string, unknown>) => {
      if (command === 'debloat_list') {
        return [
          {
            id: 'taskbar-search-icon', category: 'Taskbar', name: 'Hide search icon',
            description: 'Hides the search box.', recommendation: 'safe', privilege: 'standard',
            kind: 'registry', target: 'HKCU\\Search', windows11Only: false,
          },
        ];
      }
      if (command === 'debloat_plan') {
        return { planId: 'p1', items: [], changes: [], createdAtMs: 1 };
      }
      return args ? [] : [];
    });
  });

  it('starts with no presets selected and previews before applying', async () => {
    const user = userEvent.setup();
    render(<DebloatPage />);
    const checkbox = await screen.findByLabelText('Select Hide search icon');
    expect(checkbox).not.toBeChecked();
    expect(screen.getByRole('button', { name: /Review 0 changes/ })).toBeDisabled();

    await user.click(checkbox);
    await user.click(screen.getByRole('button', { name: /Review 1 change/ }));

    expect(vi.mocked(invoke)).toHaveBeenCalledWith('debloat_plan', { ids: ['taskbar-search-icon'] });
    expect(vi.mocked(invoke)).not.toHaveBeenCalledWith('debloat_apply', expect.anything());
    expect(await screen.findByRole('dialog')).toBeTruthy();
  });
});
