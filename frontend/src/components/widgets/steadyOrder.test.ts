import { describe, expect, it } from 'vitest';
import { steadyOrder, switchedOn } from './steadyOrder';

const ALL = ['a', 'b', 'c', 'd', 'e'];

describe('rows that stay where they are', () => {
  it('begins with those that are on', () => {
    expect(steadyOrder([], ['c', 'a'], ALL)).toEqual(['c', 'a', 'b', 'd', 'e']);
  });
  it('keeps the place of one that is switched off and on again', () => {
    const before = steadyOrder([], ['c', 'a', 'e'], ALL);
    const off = steadyOrder(before, ['c', 'e'], ALL);
    expect(off).toEqual(before);
    const on = switchedOn(off, ['c', 'e'], 'a');
    expect(on).toEqual(['c', 'a', 'e']);
    expect(steadyOrder(off, on, ALL)).toEqual(before);
    // Also the first one, and one from the end.
    expect(steadyOrder(before, ['a', 'e'], ALL)).toEqual(before);
    expect(steadyOrder(before, switchedOn(before, ['c', 'a', 'e'], 'd'), ALL)).toEqual(before);
  });
  it('leaves the corner to the one it belongs to', () => {
    expect(steadyOrder([], ['a', 'e'], ALL, 'e')).toEqual(['a', 'b', 'c', 'd', 'e']);
    // Also while it is off, so that it comes back there.
    expect(steadyOrder(['e', 'a'], ['a'], ALL, 'e')).toEqual(['a', 'b', 'c', 'd', 'e']);
    expect(steadyOrder([], ['e', 'a'], ALL, 'e').slice(0, 2)).toEqual(['e', 'a']);
  });
  it('follows the bar when something is moved there', () => {
    const before = ['c', 'x', 'a', 'b', 'e', 'd'];
    // `b` is off and stays behind `a`; what no longer exists is gone.
    expect(steadyOrder(before, ['a', 'c', 'e'], ALL)).toEqual(['a', 'b', 'c', 'e', 'd']);
  });
});
