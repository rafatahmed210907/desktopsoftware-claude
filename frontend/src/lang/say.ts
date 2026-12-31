import { Fragment, createElement } from 'react';
import type { ReactNode } from 'react';

/** English text to the same in the chosen language. Empty for English. */
export type Pack = Record<string, string>;

let pack: Pack = {};
let code = 'en';
let forms: Intl.PluralRules | null = null;
/** Texts with places for values, tried on whole sentences from the backend. */
let patterns: { find: RegExp; to: string }[] | null = null;

export function speak(language: string, texts: Pack): void {
  pack = texts;
  code = language;
  patterns = null;
  forms = language === 'en' ? null : new Intl.PluralRules(language);
}

export const language = (): string => code;

/** For dates and numbers. In English they stay as Windows has them. */
export const locale = (): string | undefined => (code === 'en' ? undefined : code);

const COMMA = ['fr', 'es', 'de', 'it', 'pt'];
/** A number with so many decimals, the way the language writes it. Quick enough for lists that change all the time. */
export const decimal = (value: number, digits: number): string => {
  const said = value.toFixed(digits);
  return COMMA.includes(code) ? said.replace('.', ',') : said;
};

const put = (words: string, values: unknown[]): string => (values.length === 0 && !words.includes('{ ') ? words : words.replace(/\{( ?)(\d+)\}/g, (whole, own: string, at: string) => (own ? `{${at}}` : at in values ? String(values[Number(at)]) : whole)));

/** The text in the chosen language, or in English while it has none. */
export function text(words: string, ...values: unknown[]): string {
  return put(pack[words] ?? words, values);
}

const form = (count: unknown, one: string, other: string): string => {
  const single = forms && typeof count === 'number' ? forms.select(count) === 'one' : count === 1;
  return single ? one : other;
};

export function plural(count: unknown, one: string, other: string, ...values: unknown[]): string {
  return text(form(count, one, other), ...values);
}

/** The same for a sentence with buttons, bold words or links in it. */
export function nodes(words: string, ...values: ReactNode[]): ReactNode {
  const parts = (pack[words] ?? words).split(/(\{ ?\d+\})/).filter(Boolean);
  return createElement(
    Fragment,
    null,
    ...parts.map((part) => {
      const own = /^\{ (\d+)\}$/.exec(part);
      if (own) return `{${own[1]}}`;
      const at = /^\{(\d+)\}$/.exec(part);
      return at ? values[Number(at[1])] : part;
    }),
  );
}

export function pluralNodes(count: unknown, one: string, other: string, ...values: ReactNode[]): ReactNode {
  return nodes(form(count, one, other), ...values);
}

/**
 * A text that comes from the backend: names and explanations of tweaks, and
 * messages. What isn't known, such as the name of a file, stays as it is.
 */
export function told(words: string): string {
  if (code === 'en' || !words) return words;
  const known = pack[words];
  if (known !== undefined) return known;
  patterns ??= Object.entries(pack)
    .filter(([from]) => /\{\d+\}/.test(from) && from.replace(/\{\d+\}/g, '').replace(/[^\p{L}]/gu, '').length >= 6)
    .sort(([a], [b]) => b.length - a.length)
    .map(([from, to]) => ({ find: new RegExp(`^${from.split(/\{\d+\}/).map((piece) => piece.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('(.+?)')}$`, 's'), to: reorder(from, to) }));
  for (const { find, to } of patterns) {
    const found = find.exec(words);
    if (found) return put(to, found.slice(1).map(told));
  }
  return words;
}

/** A name within a sentence: “the keys”, but in German still “die Tasten”. */
export function within(words: string): string {
  const said = told(words);
  return code === 'de' ? said : said.toLowerCase();
}

/** A plain value such as `dark`, as the pages write it. */
export function valueSaid(value: string): string {
  const named = value.charAt(0).toUpperCase() + value.slice(1);
  const said = told(named);
  return said === named ? value : said;
}

/** Values are found in the order of the English text, whatever their numbers are. */
const reorder = (from: string, to: string): string => {
  const order = [...from.matchAll(/\{(\d+)\}/g)].map((match) => match[1]);
  return to.replace(/\{(\d+)\}/g, (whole, at: string) => (order.includes(at) ? `{${order.indexOf(at)}}` : whole));
};
