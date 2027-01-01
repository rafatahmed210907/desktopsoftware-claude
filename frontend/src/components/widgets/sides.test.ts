import { describe, expect, it } from 'vitest';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import type { WidgetOptions } from '../../types/widgets';
import { bySide, sideOf } from './sides';

const order = ['disk', 'memory', 'pill', 'apps', 'cpu', 'status'];
const of = (patch: Partial<WidgetOptions>): WidgetOptions => ({ ...WIDGET_DEFAULTS, atEdges: true, ...patch });

describe('where a widget stands', () => {
  it('is its side of the apps until somebody says otherwise', () => {
    const options = of({});
    expect(order.map((id) => sideOf(id, order, options))).toEqual(['left', 'left', 'middle', 'middle', 'right', 'right']);
    expect(bySide(order, options)).toBeUndefined();
  });

  it('is what was chosen, and the order of each side stays', () => {
    const options = of({ barSides: { apps: 'left', disk: 'right' } });
    expect(bySide(order, options)).toEqual({ left: ['memory', 'apps'], middle: ['pill'], right: ['disk', 'cpu', 'status'] });
    expect(bySide(order, { ...options, atEdges: false })).toBeUndefined();
  });

  it('is the same for all in one pill', () => {
    const options = of({ combine: true, groups: [['disk', 'memory']], barSides: { disk: 'right' } });
    expect(sideOf('memory', order, options)).toBe('right');
  });
});
