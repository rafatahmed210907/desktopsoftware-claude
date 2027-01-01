import { describe, expect, it } from 'vitest';
import { barFit } from './fit';
import { changed, formOf, partsOf, PLAIN, radiusOf, withForm } from './forms';
import type { Rendering } from './rendering';
import { barWidth } from './rendering';

const alone = { combine: false, groups: [['cpu', 'disk']], forms: {} };

describe('the look of one widget', () => {
  it('is only kept when it differs from the others, and stays within its limits', () => {
    const wide = changed(alone, 'cpu', 'padding', 8);
    expect(wide).toEqual({ cpu: { ...PLAIN, padding: 8 } });
    expect(changed({ ...alone, forms: wide }, 'cpu', 'padding', 0)).toEqual({});
    expect(formOf(wide, 'disk')).toBe(PLAIN);
    expect(withForm({}, 'pill', { ...PLAIN, scale: 1.3 })).toEqual({ pill: { ...PLAIN, scale: 1.15 } });
    expect(withForm(wide, 'cpu', PLAIN)).toEqual({});
    expect(partsOf('search').map(({ key }) => key)).toEqual(['scale', 'padding', 'corners']);
  });

  it('has the corners of the pill it shares with others', () => {
    expect(changed({ ...alone, combine: true }, 'cpu', 'corners', 0.5)).toEqual({ cpu: { ...PLAIN, corners: 0.5 }, disk: { ...PLAIN, corners: 0.5 } });
    expect(changed(alone, 'cpu', 'corners', 0.5)).toEqual({ cpu: { ...PLAIN, corners: 0.5 } });
    const height = () => 40;
    expect(radiusOf({}, ['cpu', 'disk'], height)).toBe(20);
    expect(radiusOf({ cpu: { ...PLAIN, corners: 0.5 } }, ['cpu', 'disk'], height)).toBe(10);
    expect(radiusOf({ cpu: { ...PLAIN, scale: 1.3 } }, ['cpu'], height)).toBe(26);
  });

  it('counts for how much fits on the bar', () => {
    const islands = ['memory', 'cpu', 'pill', 'apps', 'status'];
    const options = { ...alone, size: 'normal' as const, appsInMiddle: false };
    expect(barFit(islands, 0, options, 1150).size).toBe(1);
    expect(barFit(islands, 0, { ...options, forms: { apps: { ...PLAIN, spacing: 16 } } }, 1150).size).toBeLessThan(1);
  });

  it('makes the picture as wide as the widget will be', () => {
    const layer = (width: number, cuts: [number, number][], icons = 0) => ({ file: 'x', at: [0, 0, width, 40], radius: 20, spots: [], cuts, sprites: Array.from({ length: icons }, (_, k) => ({ key: `app${k}`, at: [0, 0, 26, 26], file: 'y' })) });
    const rendering = { layers: { 'bar/cpu': layer(130, [[30, 1], [70, 0.5]]), 'bar/apps': layer(220, [], 5) }, images: {} } as unknown as Rendering;
    expect(barWidth(rendering, ['cpu', 'apps'], {})).toBe(130 + 220 + 16);
    expect(barWidth(rendering, ['cpu'], { cpu: { scale: 1.1, padding: 5, spacing: 4, corners: 1 } })).toBeCloseTo((130 + 10 + 6) * 1.1 + 8);
    expect(barWidth(rendering, ['apps'], { apps: { ...PLAIN, spacing: 10 } })).toBe(220 + 40 + 8);
  });
});
