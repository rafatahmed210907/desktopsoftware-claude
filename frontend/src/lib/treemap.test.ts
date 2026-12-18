import { describe, expect, it } from 'vitest';
import { squarify } from './treemap';

const area = (r: { width: number; height: number }) => r.width * r.height;

describe('squarify', () => {
  it('fills the box exactly, proportional to value', () => {
    const items = [6, 6, 4, 3, 2, 2, 1];
    const rects = squarify(items, (v) => v, 600, 400);
    expect(rects).toHaveLength(items.length);
    const total = rects.reduce((sum, r) => sum + area(r), 0);
    expect(total).toBeCloseTo(600 * 400, 3);
    rects.forEach((r) => expect(area(r)).toBeCloseTo((r.item / 24) * 240000, 3));
  });

  it('keeps every rectangle inside the box', () => {
    const rects = squarify([50, 20, 10, 9, 5, 3, 2, 1], (v) => v, 300, 200);
    rects.forEach((r) => {
      expect(r.x).toBeGreaterThanOrEqual(-1e-6);
      expect(r.y).toBeGreaterThanOrEqual(-1e-6);
      expect(r.x + r.width).toBeLessThanOrEqual(300 + 1e-6);
      expect(r.y + r.height).toBeLessThanOrEqual(200 + 1e-6);
    });
  });

  it('produces near-square tiles for equal values', () => {
    const rects = squarify([1, 1, 1, 1], (v) => v, 200, 200);
    rects.forEach((r) => expect(Math.max(r.width / r.height, r.height / r.width)).toBeLessThan(1.01));
  });

  it('drops zero sizes and handles empty input', () => {
    expect(squarify([0, 0], (v) => v, 100, 100)).toEqual([]);
    expect(squarify([5, 0], (v) => v, 100, 100)).toHaveLength(1);
    expect(squarify([], (v: number) => v, 100, 100)).toEqual([]);
  });
});
