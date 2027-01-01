import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import type { UpdateInfo, UpdaterInfo } from '../../types/update';
import { UpdaterPage } from './UpdaterPage';
import { downloadSize } from './useUpdateFlow';

vi.mock('../../lib/bridge', () => ({ invoke: vi.fn() }));

const available = {
  version: '9.0.0', channel: 'stable', notes: '### Added\n\n- A shiny thing.\n', publishedAt: '2026-12-20T00:00:00Z',
  assetName: 'x-portable.zip', assetSize: 1, assetUrl: '', installer: null,
};

function mockBridge(signingConfigured: boolean) {
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === 'updater_info') {
      return { currentVersion: '1.1.0', installKind: 'installed', signingConfigured, channel: 'stable', staged: null };
    }
    if (command === 'updater_check') return { phase: 'idle', detail: 'Version 9.0.0 is available.', available };
    return { phase: 'idle', detail: '', available: null };
  });
}

describe('UpdaterPage', () => {
  beforeEach(() => vi.mocked(invoke).mockReset());

  it('reports updates but never offers an unverified install', async () => {
    mockBridge(false);
    const user = userEvent.setup();
    render(<UpdaterPage />);
    await user.click(await screen.findByRole('button', { name: 'Check for updates' }));
    expect(await screen.findByText('Version 9.0.0 is available')).toBeTruthy();
    expect(screen.getByText(/No signing key is configured/)).toBeTruthy();
    expect(screen.getByText('A shiny thing.')).toBeTruthy();
    expect(screen.queryByRole('button', { name: /install/i })).toBeNull();
    expect(screen.getByRole('button', { name: /Open release page/ })).toBeTruthy();
  });

  it('offers download and install when the build can verify signatures', async () => {
    mockBridge(true);
    const user = userEvent.setup();
    render(<UpdaterPage />);
    await user.click(await screen.findByRole('button', { name: 'Check for updates' }));
    expect(await screen.findByRole('button', { name: /Download and install/ })).toBeTruthy();
  });

  it('names the size of what is really downloaded', () => {
    const file = (size: number) => ({ name: '', size, url: '' });
    const info = { ...available, assetSize: 10, installer: file(7), small: file(2) } as UpdateInfo;
    const copy = (more: Partial<UpdaterInfo>) => ({ installKind: 'installed', signingConfigured: true, updaterAvailable: true, ...more }) as UpdaterInfo;
    expect(downloadSize(info, copy({}))).toBe(2);
    expect(downloadSize(info, copy({ installKind: 'portable' }))).toBe(2);
    expect(downloadSize(info, copy({ installKind: 'standalone' }))).toBe(10);
    expect(downloadSize(info, copy({ updaterAvailable: false }))).toBe(7);
    expect(downloadSize({ ...info, small: null }, copy({}))).toBe(7);
  });
});
