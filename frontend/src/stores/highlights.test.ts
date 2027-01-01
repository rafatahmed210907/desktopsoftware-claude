import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ROUTES } from '../components/app-shell/routes';
import { ISLANDS, islandInfo } from '../components/widgets/catalog';
import { TOOLS } from '../components/widgets/features';
import { settingsOf } from '../components/widgets/settings';
import { HIGHLIGHTS } from '../data/highlights';

const load = async () => {
  vi.resetModules();
  return (await import('./highlights')).useHighlights;
};
const of = (version: string) => HIGHLIGHTS.filter((item) => item.version === version).map((item) => item.id);
const newest = [...of('1.6.3'), ...of('1.6.4'), ...of('1.6.5')];
const all = HIGHLIGHTS.map((item) => item.id);
const pages = Object.values(import.meta.glob<string>('../components/*/*.tsx', { query: '?raw', import: 'default', eager: true })).join('\n');

describe('what an update has brought', () => {
  beforeEach(() => localStorage.clear());

  it('is marked after an update, and only until it has been seen', async () => {
    localStorage.setItem('aio-last-seen-version', '1.6.1');
    let store = await load();
    expect(store.getState().fresh).toEqual(all);
    store.getState().see(['atEdges', 'forms']);
    // The new version has been started, and once more.
    localStorage.setItem('aio-last-seen-version', '1.6.3');
    store = await load();
    expect(store.getState().fresh).toEqual(all.filter((id) => id !== 'atEdges' && id !== 'forms'));
  });

  it('is not marked for somebody who has just installed the app', async () => {
    let store = await load();
    expect(store.getState().fresh).toEqual([]);
    localStorage.setItem('aio-last-seen-version', '1.6.3');
    store = await load();
    expect(store.getState().fresh).toEqual([]);
  });

  it('is only what came after the version that was installed first', async () => {
    localStorage.setItem('aio-highlights-from', '1.6.2');
    localStorage.setItem('aio-last-seen-version', '1.6.2');
    expect((await load()).getState().fresh).toEqual(newest);
  });

  it('is marked for those who tried this version before it had highlights', async () => {
    localStorage.setItem('aio-last-seen-version', '1.6.2');
    expect((await load()).getState().fresh).toEqual(all);
  });

  it('can be switched off, and shown again', async () => {
    localStorage.setItem('aio-last-seen-version', '1.6.1');
    const store = await load();
    store.getState().setOn(false);
    expect((await load()).getState().on).toBe(false);
    store.getState().see(all);
    store.getState().again();
    expect(store.getState()).toMatchObject({ on: true, fresh: of('1.6.5') });
    expect((await load()).getState()).toMatchObject({ on: true, fresh: of('1.6.5') });
  });

  it('names things that are really there', () => {
    for (const { id, view, title } of HIGHLIGHTS) {
      expect(ROUTES.some((route) => route.id === view), id).toBe(true);
      if (view === 'widgetInside') expect(TOOLS.some((tool) => tool.name === title), id).toBe(true);
      else if (ISLANDS.some((island) => island.id === id)) expect(islandInfo(id).label, id).toBe(title);
      // Where it is no option of the widgets, the page marks it itself.
      else if (!view.startsWith('widget')) expect(pages, id).toContain(`<NewSpot id="${id}"`);
      else expect(settingsOf(view).find((setting) => setting.title === title)?.keys, id).toContain(id);
    }
  });
});
