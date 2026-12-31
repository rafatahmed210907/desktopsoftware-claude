import { describe, expect, it } from 'vitest';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import { enlarged, swapped, TILE_LABELS, tileOrder } from './tiles';

const all = WIDGET_DEFAULTS.quickTiles;

describe('the tiles of quick settings', () => {
  it('has a name for each of them', () => {
    expect(Object.keys(TILE_LABELS)).toEqual(all);
  });
  it('loses none, whatever was saved', () => {
    expect(tileOrder(['focus', 'focus', 'unknown', 'wifi'])).toHaveLength(all.length);
    expect(tileOrder(['focus', 'wifi']).slice(0, 3)).toEqual(['focus', 'wifi', 'bluetooth']);
  });
  it('puts the displays where the power was', () => {
    const next = enlarged(all, [], 'displays');
    expect(next.slice(0, 4)).toEqual(['wifi', 'bluetooth', 'sound', 'displays']);
    expect(next.indexOf('power')).toBe(all.indexOf('displays'));
  });
  it('takes a large place that is free first', () => {
    expect(enlarged(all, ['wifi'], 'displays').slice(0, 4)).toEqual(['displays', 'bluetooth', 'sound', 'power']);
  });
  it('swaps two and leaves the others', () => {
    expect(swapped(['a', 'b', 'c'], 0, 1)).toEqual(['b', 'a', 'c']);
  });
});
