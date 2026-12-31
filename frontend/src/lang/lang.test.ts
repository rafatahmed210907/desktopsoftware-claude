import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { collect } from '../../lang/collect.mjs';
import backend from './backend.json';
import { LANGUAGES, languageOfWindows } from './languages';
import same from './same.json';
import { nodes, plural, speak, text, told } from './say';
import type { Pack } from './say';
import texts from './texts.json';

const packs = import.meta.glob<Pack>(['./*.json', '!./texts.json', '!./backend.json', '!./same.json'], { eager: true, import: 'default' });
const others = LANGUAGES.filter(({ code }) => code !== 'en');
const needed = [...new Set([...Object.values(texts).flat(), ...backend])].filter((key) => !same.includes(key));
const places = (words: string) => [...words.matchAll(/\{\d+\}/g)].map(([place]) => place).sort();

describe('the languages', () => {
  it('know every text of the pages (else: npm run texts, then translate what is new)', () => {
    const { out, notes } = collect(resolve(import.meta.dirname, '../..'));
    expect(out).toEqual(texts);
    expect(notes).toEqual([]);
  });

  it.each(others.map(({ code }) => code))('%s has all of them, with their values', (code) => {
    const pack = packs[`./${code}.json`]!;
    expect(needed.filter((key) => !pack[key]?.trim())).toEqual([]);
    expect(Object.entries(pack).filter(([key, words]) => places(key).join() !== places(words).join()).map(([key]) => key)).toEqual([]);
    expect(Object.keys(pack).filter((key) => !needed.includes(key))).toEqual([]);
  });

  it('know the tweaks and apps of Debloat', () => {
    const data = (name: string) => JSON.parse(readFileSync(resolve(import.meta.dirname, `../../../crates/core-debloat/data/${name}.json`), 'utf8'));
    const [labels, extras, presets] = [data('labels'), data('extras'), data('presets')];
    const shown = [...Object.values(labels.features), ...extras.features, ...extras.tasks, ...presets] as { name?: string; description?: string }[];
    const apps = Object.values(labels.apps) as { description: string }[];
    const words = [...shown.flatMap(({ name, description }) => [name, description]), ...apps.map(({ description }) => description)].filter((item): item is string => !!item);
    const known = new Set([...needed, ...same]);
    expect(words.filter((item) => !known.has(item))).toEqual([]);
  });
});

describe('the start of the app', () => {
  it('loads no list with texts before the language is known', () => {
    const root = resolve(import.meta.dirname, '../..');
    const seen = new Set<string>();
    const follow = (path: string) => {
      if (seen.has(path)) return;
      seen.add(path);
      for (const [line, target] of readFileSync(resolve(root, path), 'utf8').matchAll(/^(?:import|export)\b[^;]*?from '(\.[^']+)';/gm)) {
        if (/^import type\b/.test(line) || /\.(json|css)$/.test(target!)) continue;
        const base = resolve(root, path, '..', target!).slice(root.length + 1).replace(/\\/g, '/');
        const file = [`${base}.ts`, `${base}.tsx`].find((candidate) => existsSync(resolve(root, candidate)));
        if (file) follow(file);
      }
    };
    follow('src/main.tsx');
    follow('src/components/language/LanguageScreens.tsx');
    expect(seen.size).toBeGreaterThan(5);
    // These say their texts only while they are drawn.
    const drawn = ['src/components/feedback/ErrorBoundary.tsx', 'src/components/language/LanguageScreens.tsx'];
    expect([...seen].filter((path) => path in texts && !drawn.includes(path))).toEqual([]);
  });
});

describe('a language', () => {
  afterEach(() => speak('en', {}));

  it('puts values where the sentence wants them, and stays English where it has no text', () => {
    speak('ja', { '{0} of {1} files': '{1} 個中 {0} 個', 'Delete {0}?': '{0} を削除しますか？', 'Download failed: {0}': '失敗: {0}', 'The server could not be reached.': '接続できません。' });
    expect(text('{0} of {1} files', 2, 5)).toBe('5 個中 2 個');
    expect(text('Nobody has translated {0}', 1)).toBe('Nobody has translated 1');
    expect(told('Delete C:\\a b.txt?')).toBe('C:\\a b.txt を削除しますか？');
    expect(told('Download failed: The server could not be reached.')).toBe('失敗: 接続できません。');
    expect(told('report.pdf')).toBe('report.pdf');
    expect(nodes('Delete {0}?', 'x')).toMatchObject({ props: { children: ['x', ' を削除しますか？'] } });
  });

  it('counts as it is used to', () => {
    speak('fr', { '{0} file': '{0} fichier', '{0} files': '{0} fichiers' });
    expect([0, 1, 2].map((n) => plural(n, '{0} file', '{0} files', n))).toEqual(['0 fichier', '1 fichier', '2 fichiers']);
    speak('ja', { '{0} files': '{0} 個' });
    expect(plural(1, '{0} file', '{0} files', 1)).toBe('1 個');
  });

  it('is offered as Windows speaks', () => {
    expect(languageOfWindows(['fr-CA', 'en']).code).toBe('fr');
    expect(languageOfWindows(['zh-TW', 'ja-JP']).code).toBe('ja');
    expect(languageOfWindows(['zh-Hans-CN']).code).toBe('zh-CN');
    expect(languageOfWindows(['bn-BD']).code).toBe('en');
  });
});
