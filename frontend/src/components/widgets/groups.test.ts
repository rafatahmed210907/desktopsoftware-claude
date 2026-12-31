import { describe, expect, it } from 'vitest';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import { appsInMiddle, balanced, barFit } from './fit';
import { gathered, moveInBar, runs, together, toggleSection } from './groups';

const on = { combine: true, groups: [['cpu', 'disk', 'memory'], ['status', 'ai']] };

describe('combined widgets', () => {
  it('stand side by side, where the first one is', () => {
    const order = ['disk', 'pill', 'cpu', 'apps', 'memory', 'status', 'network', 'ai'];
    expect(gathered(order, on)).toEqual(['disk', 'cpu', 'memory', 'pill', 'apps', 'status', 'ai', 'network']);
    expect(gathered(order, { ...on, combine: false })).toBe(order);
    expect(gathered(['pill', 'apps'], on)).toEqual(['pill', 'apps']);
  });

  it('are in one pill only', () => {
    expect(toggleSection(on.groups, 1, 'cpu')).toEqual([['disk', 'memory'], ['status', 'ai', 'cpu']]);
    expect(toggleSection(on.groups, 0, 'cpu')).toEqual([['disk', 'memory'], ['status', 'ai']]);
  });

  it('move as one, and others go past them as one', () => {
    const order = ['pill', 'disk', 'cpu', 'memory', 'apps', 'show-desktop'];
    expect(moveInBar(order, 0, 1, on)).toEqual(['disk', 'cpu', 'memory', 'pill', 'apps', 'show-desktop']);
    expect(moveInBar(order, 4, -1, on)).toEqual(['pill', 'apps', 'disk', 'cpu', 'memory', 'show-desktop']);
    expect(moveInBar(order, 3, 1, on)).toEqual(['pill', 'apps', 'disk', 'cpu', 'memory', 'show-desktop']);
    expect(moveInBar(order, 2, 1, on)).toEqual(['pill', 'disk', 'memory', 'cpu', 'apps', 'show-desktop']);
    expect(moveInBar(order, 0, -1, on)).toBe(order);
    const last = ['pill', 'disk', 'cpu', 'show-desktop'];
    expect(moveInBar(last, 2, 1, on)).toBe(last);
    expect(runs(order, on)).toEqual([['pill'], ['disk', 'cpu', 'memory'], ['apps'], ['show-desktop']]);
  });

  it('go to the other side together when there is no room', () => {
    const order = ['apps', 'pill', 'status', 'memory', 'cpu', 'disk'];
    const one = together({ combine: true, groups: [['memory', 'cpu', 'disk']] });
    expect(balanced(order, 0, 1200, one)).toEqual(['memory', 'cpu', 'disk', 'apps', 'pill', 'status']);
    expect(balanced(order, 0, 900, () => true)).toEqual(order);
  });

  it('keep their size and stand in the middle when nearly all are in one pill', () => {
    const all = ['cpu', 'task-manager', 'search', 'pill', 'tray', 'status', 'ai', 'steam', 'show-desktop'];
    const options = { size: 'normal' as const, appsInMiddle: true, combine: true, groups: [all], forms: {} };
    expect(barFit([...all, 'apps'], 8, options, 1920).size).toBe(1);
    expect(appsInMiddle([...all, 'apps'], 8, 1920, together(options))).toBe(false);
    expect(appsInMiddle(['disk', 'memory', 'pill', 'apps', 'status', 'ai'], 0, 1920, together({ combine: true, groups: [['disk', 'memory']] }))).toBe(true);
    expect(barFit([...all, 'apps'], 8, { ...options, groups: [[...all, 'apps']] }, 1920).size).toBe(1);
  });

  it('start with three that are on the bar', () => {
    expect(WIDGET_DEFAULTS.combine).toBe(false);
    expect(WIDGET_DEFAULTS.groups[0]!.every((id) => WIDGET_DEFAULTS.islands.includes(id))).toBe(true);
  });
});
