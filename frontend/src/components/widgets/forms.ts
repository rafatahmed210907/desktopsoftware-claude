import type { WidgetForm, WidgetOptions } from '../../types/widgets';
import { groupOf } from './groups';

/*
 * How a widget of the bar differs from the others. The same limits as in the
 * widgets (smooth_core::config::Form).
 */

type Forms = WidgetOptions['forms'];

/** How every widget comes. */
export const PLAIN: WidgetForm = { scale: 1, padding: 0, spacing: 0, corners: 1 };

export interface Part {
  key: keyof WidgetForm;
  label: string;
  hint: string;
  min: number;
  max: number;
  step: number;
  unit: 'percent' | 'pixels';
}

export const PARTS: Part[] = [
  { key: 'scale', label: 'Size', hint: 'The whole widget, with its text and pictures.', min: 0.75, max: 1.3, step: 0.01, unit: 'percent' },
  { key: 'padding', label: 'Padding', hint: 'Room at its left and right end.', min: -4, max: 24, step: 1, unit: 'pixels' },
  { key: 'spacing', label: 'Spacing', hint: 'Room between the things in it.', min: -4, max: 16, step: 1, unit: 'pixels' },
  { key: 'corners', label: 'Corner radius', hint: '0 % is square, 100 % is round.', min: 0, max: 1, step: 0.01, unit: 'percent' },
];

/** These hold one round thing each, with nothing to move apart. */
const SINGLE = ['ai', 'wallpaper', 'show-desktop', 'voice', 'search', 'music'];

/** What can be changed on this widget, and how far. The greeting is higher than the others, so it grows less. */
export function partsOf(id: string): Part[] {
  return PARTS.filter(({ key }) => key !== 'spacing' || !SINGLE.includes(id)).map((part) => (id === 'pill' && part.key === 'scale' ? { ...part, max: 1.15 } : part));
}

export const formOf = (forms: Forms, id: string): WidgetForm => forms[id] ?? PLAIN;

const isPlain = (form: WidgetForm) => PARTS.every(({ key }) => form[key] === PLAIN[key]);

/** The forms with this one in them, within its limits. A widget that looks like all the others is not in the list. */
export function withForm(forms: Forms, id: string, form: WidgetForm): Forms {
  const next = { ...forms };
  delete next[id];
  const within = { ...form };
  for (const { key, min, max } of partsOf(id)) within[key] = Math.min(max, Math.max(min, form[key]));
  return isPlain(within) ? next : { ...next, [id]: within };
}

/** One part of a form changed. Widgets that share a pill share its corners. */
export function changed(options: Pick<WidgetOptions, 'forms' | 'combine' | 'groups'>, id: string, key: keyof WidgetForm, value: number): Forms {
  const all = key === 'corners' ? (options.groups[groupOf(options, id)] ?? [id]) : [id];
  return all.reduce((forms, one) => withForm(forms, one, { ...formOf(forms, one), [key]: value }), options.forms);
}

/** How round a pill with these widgets is, in pixels: like its least round one. */
export function radiusOf(forms: Forms, ids: string[], height: (id: string) => number): number {
  const own = ids.map((id) => formOf(forms, id));
  const high = Math.max(...ids.map((id) => height(id) * formOf(forms, id).scale));
  return Math.min(high / 2, 24 * Math.max(1, ...own.map(({ scale }) => scale))) * Math.min(...own.map(({ corners }) => corners));
}
