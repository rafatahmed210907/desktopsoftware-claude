import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { isHere, ROUTES } from '../app-shell/routes';
import { MOVED } from '../../data/moved';
import { settingsOf } from '../widgets/settings';

/** As after a start of the app on a PC that had `version` before. */
async function start(version: string | null) {
  vi.resetModules();
  if (version) localStorage.setItem('aio-last-seen-version', version);
  return { ...(await import('./MovedHere')), ...(await import('../../stores/uiStore')) };
}

describe('what has another place now', () => {
  beforeEach(() => {
    localStorage.clear();
    cleanup();
  });

  it('is said where it was, leads there, and then is not said again', async () => {
    const { MovedHere, useUiStore } = await start('1.6.4');
    const view = render(<MovedHere view="widgetKeys" />);
    expect(screen.getByText(/“Start with Windows” has moved\. It is under .*Settings now\./)).toBeInTheDocument();
    fireEvent.click(screen.getAllByRole('button', { name: 'Show me' })[0]!);
    expect(useUiStore.getState().view).toBe('settings');
    expect(screen.queryByText(/“Start with Windows”/)).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Close: Use the task manager of Windows' }));
    expect(view.container).toBeEmptyDOMElement();
    view.unmount();
    const again = await start(null);
    expect(render(<again.MovedHere view="widgetKeys" />).container).toBeEmptyDOMElement();
  });

  it('is no news for somebody who never knew the old place, nor on other pages', async () => {
    const fresh = await start(null);
    expect(render(<fresh.MovedHere view="widgetKeys" />).container).toBeEmptyDOMElement();
    cleanup();
    localStorage.clear();
    const old = await start('1.6.4');
    expect(render(<old.MovedHere view="cleaner" />).container).toBeEmptyDOMElement();
  });

  it('leads to what is really there, and not to where it was', () => {
    for (const { from, to, title, id } of MOVED) {
      expect(ROUTES.some((route) => route.id === from) && isHere(to.view), id).toBe(true);
      if (to.view.startsWith('widget')) expect(settingsOf(to.view).some((setting) => setting.title === to.spot), id).toBe(true);
      if (from.startsWith('widget')) expect(settingsOf(from).some((setting) => setting.title === title), id).toBe(false);
    }
  });
});
