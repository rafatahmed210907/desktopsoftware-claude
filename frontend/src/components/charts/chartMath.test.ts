import { describe, expect, it } from 'vitest';
import {
  areaPath,
  donutSegmentAt,
  donutSegments,
  linePath,
  nearestIndex,
  scaleX,
  scaleY,
} from './chartMath';

describe('chartMath', () => {
  it('scaleY inverts and clamps', () => {
    expect(scaleY(0, 100, 200)).toBe(200);
    expect(scaleY(100, 100, 200)).toBe(0);
    expect(scaleY(150, 100, 200)).toBe(0);
    expect(scaleY(50, 100, 200)).toBe(100);
  });

  it('scaleY handles zero max', () => {
    expect(scaleY(10, 0, 50)).toBe(50);
  });

  it('scaleX spreads evenly', () => {
    expect(scaleX(0, 3, 100)).toBe(0);
    expect(scaleX(1, 3, 100)).toBe(50);
    expect(scaleX(2, 3, 100)).toBe(100);
    expect(scaleX(0, 1, 100)).toBe(0);
  });

  it('linePath starts with M and continues with L', () => {
    const path = linePath([0, 50, 100], 100, 100);
    expect(path.startsWith('M')).toBe(true);
    expect((path.match(/L/g) ?? []).length).toBe(2);
  });

  it('empty input produces empty paths', () => {
    expect(linePath([], 100, 100)).toBe('');
    expect(areaPath([], 100, 100)).toBe('');
  });

  it('donut segments sum to the circle', () => {
    const circumference = 100;
    const segments = donutSegments([1, 1, 2], circumference);
    expect(segments.reduce((s, seg) => s + seg.length, 0)).toBeCloseTo(100);
    expect(segments[2]?.length).toBeCloseTo(50);
  });

  it('donut handles all-zero values', () => {
    expect(donutSegments([0, 0], 100)).toEqual([
      { offset: 0, length: 0 },
      { offset: 0, length: 0 },
    ]);
  });

  it('nearestIndex snaps to the closest sample and clamps', () => {
    expect(nearestIndex(0, 5)).toBe(0);
    expect(nearestIndex(0.5, 5)).toBe(2);
    expect(nearestIndex(1, 5)).toBe(4);
    expect(nearestIndex(-1, 5)).toBe(0);
    expect(nearestIndex(2, 5)).toBe(4);
    expect(nearestIndex(0.4, 1)).toBe(0);
  });

  it('donutSegmentAt maps clockwise fractions to slices', () => {
    const values = [1, 1, 2]; // 25% / 25% / 50%
    expect(donutSegmentAt(values, 0)).toBe(0);
    expect(donutSegmentAt(values, 0.2)).toBe(0);
    expect(donutSegmentAt(values, 0.3)).toBe(1);
    expect(donutSegmentAt(values, 0.6)).toBe(2);
    expect(donutSegmentAt(values, 0.99)).toBe(2);
    // Wraps around and handles empty input.
    expect(donutSegmentAt(values, 1)).toBe(0);
    expect(donutSegmentAt([], 0.5)).toBe(0);
    expect(donutSegmentAt([0, 0], 0.5)).toBe(0);
  });
});
