import { describe, expect, it } from 'vitest';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import { cleanCalendar, cleanGithub, cleanPath, cleanSite, ISLANDS, isShown, islandInfo, moveIsland, partsFor, toggleIsland } from './catalog';

describe('widget catalog', () => {
  it('adds and removes islands without touching the rest', () => {
    expect(toggleIsland(['status', 'pill'], 'cpu')).toEqual(['cpu', 'status', 'pill']);
    expect(toggleIsland(['cpu', 'status', 'pill'], 'cpu')).toEqual(['status', 'pill']);
  });

  it('moves islands and stops at the ends', () => {
    expect(moveIsland(['a', 'b', 'c'], 0, 1)).toEqual(['b', 'a', 'c']);
    expect(moveIsland(['a', 'b', 'c'], 2, -1)).toEqual(['a', 'c', 'b']);
    expect(moveIsland(['a', 'b'], 0, -1)).toEqual(['a', 'b']);
    expect(moveIsland(['a', 'b'], 1, 1)).toEqual(['a', 'b']);
  });

  it('keeps the desktop button in its corner while others move', () => {
    expect(moveIsland(['a', 'b', 'show-desktop'], 1, 1)).toEqual(['a', 'b', 'show-desktop']);
    expect(moveIsland(['a', 'b', 'show-desktop'], 0, 1)).toEqual(['b', 'a', 'show-desktop']);
    expect(moveIsland(['a', 'b', 'show-desktop'], 2, -1)).toEqual(['a', 'show-desktop', 'b']);
  });

  it('takes addresses and paths the way people paste them', () => {
    expect(cleanCalendar(' webcal://p1.icloud.com/x.ics ')).toBe('https://p1.icloud.com/x.ics');
    expect(cleanPath('"C:\\limits.json"')).toBe('C:\\limits.json');
    expect(cleanGithub('https://github.com/ada/')).toBe('ada');
    expect(cleanGithub('@ada')).toBe('ada');
    expect(cleanGithub('ada')).toBe('ada');
  });

  it('takes the website from any link', () => {
    for (const link of ['https://www.youtube.com/watch?v=abc', 'youtube.com', ' HTTP://m.YouTube.com:443/ ', 'https://youtu.be/abc']) expect(cleanSite(link)).toBe('youtube.com');
    expect(cleanSite('https://music.youtube.com/')).toBe('music.youtube.com');
    for (const no of ['', 'youtube', 'https://', 'a b.com', '127.0.0.1', 'C:\\file.exe']) expect(cleanSite(no)).toBe('');
  });

  it('has the three fixed islands and copes with unknown ones', () => {
    expect(ISLANDS.filter((island) => island.fixed).map((island) => island.id)).toEqual(['status', 'pill', 'apps']);
    expect(islandInfo('moon').label).toBe('moon');
  });

  it('tells what is seen of the parts that keep their place', () => {
    expect(isShown('pill', WIDGET_DEFAULTS)).toBe(true);
    expect(isShown('pill', { ...WIDGET_DEFAULTS, showPill: false })).toBe(false);
    expect(isShown('status', { ...WIDGET_DEFAULTS, showWeather: false, showQuick: false })).toBe(true);
    expect(isShown('status', { ...WIDGET_DEFAULTS, showWeather: false, showQuick: false, showClock: false })).toBe(false);
    expect(isShown('apps', WIDGET_DEFAULTS)).toBe(true);
    expect(isShown('github', WIDGET_DEFAULTS)).toBe(false);
  });

  it('mentions battery and power saving on laptops only', () => {
    const quick = (battery: boolean) => partsFor(battery).find((part) => part.view === 'quick')?.what;
    expect(quick(true)).toMatch(/battery and power saving/);
    expect(quick(false)).not.toMatch(/battery|power/);
  });
});
