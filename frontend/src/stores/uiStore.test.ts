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
