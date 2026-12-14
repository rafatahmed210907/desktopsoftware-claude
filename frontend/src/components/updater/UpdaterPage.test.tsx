import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import { UpdaterPage } from './UpdaterPage';

vi.mock('../../lib/bridge', () => ({ invoke: vi.fn() }));

describe('UpdaterPage', () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === 'updater_signing_configured') return false;
      if (command === 'updater_check') {
        return {
          phase: 'ready', detail: 'Version 9.0.0 is available.',
          available: { version: '9.0.0', channel: 'stable', notes: 'New things', publishedAt: '', assetName: 'x.zip', assetSize: 1, assetUrl: '' },
        };
      }
      return { phase: 'idle', detail: 'You are up to date.', available: null };
    });
  });

  it('reports updates but never offers an unverified install', async () => {
    const user = userEvent.setup();
    render(<UpdaterPage />);
    await user.click(screen.getByRole('button', { name: 'Check for updates' }));
    expect(await screen.findByText('Version 9.0.0 is available')).toBeTruthy();
    expect(screen.getByText(/No signing key is configured/)).toBeTruthy();
    expect(screen.queryByRole('button', { name: /install/i })).toBeNull();
  });
});
