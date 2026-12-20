import { beforeEach, describe, expect, it } from 'vitest';
import { useUiStore } from './uiStore';

describe('uiStore navigation history', () => {
  beforeEach(() => {
    useUiStore.setState({ view: 'dashboard', back: [], forward: [] });
  });

  it('goes back and forward through visited pages', () => {
    const { navigate } = useUiStore.getState();
    navigate('cleaner');
    navigate('debloat');
    useUiStore.getState().goBack();
    expect(useUiStore.getState().view).toBe('cleaner');
    useUiStore.getState().goBack();
    expect(useUiStore.getState().view).toBe('dashboard');
    useUiStore.getState().goForward();
    expect(useUiStore.getState().view).toBe('cleaner');
  });

  it('drops forward history on a fresh navigation and ignores same-page clicks', () => {
    const { navigate } = useUiStore.getState();
    navigate('cleaner');
    useUiStore.getState().goBack();
    navigate('cleaner');
    navigate('cleaner');
    expect(useUiStore.getState().forward).toEqual([]);
    expect(useUiStore.getState().back).toEqual(['dashboard']);
  });

  it('does nothing at either end', () => {
    useUiStore.getState().goBack();
    useUiStore.getState().goForward();
    expect(useUiStore.getState().view).toBe('dashboard');
  });
});

describe('uiStore modes', () => {
  beforeEach(() => {
    useUiStore.setState({ view: 'dashboard', mode: 'utility', lastView: { utility: 'dashboard', drivers: 'driverScan' }, back: [], forward: [] });
  });

  it('switches sidebars and remembers the last page of each mode', () => {
    const state = useUiStore.getState();
    state.navigate('cleaner');
    state.switchMode('drivers');
    expect(useUiStore.getState()).toMatchObject({ view: 'driverScan', mode: 'drivers' });
    useUiStore.getState().navigate('driverBackup');
    useUiStore.getState().switchMode('utility');
    expect(useUiStore.getState()).toMatchObject({ view: 'cleaner', mode: 'utility' });
    useUiStore.getState().switchMode('drivers');
    expect(useUiStore.getState().view).toBe('driverBackup');
  });

  it('keeps the current mode on shared pages and follows Back across modes', () => {
    const state = useUiStore.getState();
    state.switchMode('drivers');
    useUiStore.getState().navigate('settings');
    expect(useUiStore.getState().mode).toBe('drivers');
    useUiStore.getState().goBack();
    useUiStore.getState().goBack();
    expect(useUiStore.getState()).toMatchObject({ view: 'dashboard', mode: 'utility' });
  });
});
