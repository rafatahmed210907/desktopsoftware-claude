import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../lib/bridge';
import type { StartupEntry } from '../types/maintenance';
import type { UpdateStatus } from '../types/update';
import { useInsights } from './insightsStore';

vi.mock('../lib/bridge', () => ({ invoke: vi.fn() }));

const found = { phase: 'idle', detail: '', available: { version: '9.0.0' } } as UpdateStatus;

describe('refresh', () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
  });

  it('does not overwrite what a page or the update check wrote meanwhile', async () => {
    const startup = [{ id: 'a' }] as StartupEntry[];
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === 'updater_status') {
        // The automatic check ends while the rest still loads.
        useInsights.getState().setUpdate(found);
        return { phase: 'idle', detail: '', available: null };
      }
      return command === 'startup_list' ? startup : null;
    });
    await useInsights.getState().refresh();
    expect(useInsights.getState().update).toBe(found);
    expect(useInsights.getState().startup).toBe(startup);
  });

  it('counts only tweaks that can be taken back, not the apps that can be removed', async () => {
    const catalog = ['registryValue', 'scheduledTask', 'appx', 'appx', 'appx'].map((kind, index) => ({ id: `${index}`, kind }));
    vi.mocked(invoke).mockImplementation(async (command: string) => (command === 'debloat_list' ? catalog : null));
    await useInsights.getState().refresh();
    expect(useInsights.getState().debloatTotal).toBe(2);
  });
});
