import { describe, expect, it } from 'vitest';
import type { DebloatItem } from '../types/maintenance';
import type { DeskItem } from '../types/widgets';
import { compare, portable, readTransfer, type Transfer } from './transfer';
import { WIDGET_DEFAULTS } from './widgetDefaults';

const card = (kind: DeskItem['kind'], screen = 'DISPLAY#1') => ({ ...WIDGET_DEFAULTS.desktopItems[0]!, kind, screen });
const tweak = (id: string, kind: DebloatItem['kind'] = 'registry') => ({ id, name: id, kind, privilege: 'standard' }) as DebloatItem;
const file = (more: Partial<Transfer>): Transfer => ({ kind: 'desktop-utility-settings', format: 1, app: '1.6.3', savedAt: '', ...more });
const plans = [
  { guid: 'a', name: 'Balanced', active: true },
  { guid: 'b', name: 'High performance', active: false },
];

describe('settings for another PC', () => {
  it('leaves out what belongs to the person or to this PC', () => {
    const out = portable({ ...WIDGET_DEFAULTS, name: 'Me', calendars: ['https://secret'], screensOff: ['x'], startIcon: 'C:\\me.png', magnify: false, desktopItems: [card('clock'), card('note'), card('picture')] });
    for (const key of ['name', 'calendars', 'screensOff', 'startIcon', 'town', 'github']) expect(out).not.toHaveProperty(key);
    expect(out.magnify).toBe(false);
    expect(out.desktopItems).toEqual([card('clock', '')]);
    expect(JSON.stringify(out)).not.toContain('secret');
  });
  it('takes only its own files', () => {
    for (const wrong of [null, 1, [], {}, { kind: 'desktop-utility-settings', format: 2 }]) expect(readTransfer(wrong)).toBeNull();
    expect(readTransfer({ kind: 'desktop-utility-settings', format: 1, tweaks: ['a', 5], widgets: [], powerPlan: { guid: 1 } })).toEqual(file({ app: '', tweaks: ['a'] }));
  });
  it('shows what would change, and nothing that is so already', () => {
    const here = { items: [tweak('on'), tweak('off'), tweak('app', 'appx')], active: ['on'], widgets: { ...WIDGET_DEFAULTS, desktopItems: [card('note')] }, plans };
    const seen = compare(file({ tweaks: ['on', 'off', 'app', 'gone'], widgets: { magnify: !WIDGET_DEFAULTS.magnify, iconSize: WIDGET_DEFAULTS.iconSize, desktopItems: [card('clock', '')], name: 'You' }, powerPlan: { guid: 'z', name: 'High performance' } }), here);
    expect(seen.tweaks.map(({ id }) => id)).toEqual(['off']);
    expect([seen.already, seen.unknown]).toEqual([1, 2]);
    expect(seen.widgets).toEqual({ magnify: !WIDGET_DEFAULTS.magnify, desktopItems: [card('clock', ''), card('note')] });
    expect(seen.plan?.guid).toBe('b');
  });
  it('refuses values of the wrong kind and names a plan that is missing', () => {
    const seen = compare(file({ widgets: { magnify: 'yes', islands: {}, nonsense: 1 } as never, powerPlan: { guid: 'z', name: 'Mine' } }), { items: [], active: [], widgets: WIDGET_DEFAULTS, plans });
    expect(seen.widgets).toEqual({});
    expect([seen.plan, seen.planMissing]).toEqual([null, 'Mine']);
  });
});
