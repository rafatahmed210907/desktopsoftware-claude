import { invoke as callBackend } from '@tauri-apps/api/core';
import type { AppSettings } from '../types/models';
import { LANGUAGES, languageOf } from './languages';
import { speak } from './say';
import type { Pack } from './say';

/** The choice, where the page finds it before the backend answers. */
const KEY = 'aio-language';
/** Written at every start since long before there were languages. */
const USED_BEFORE = 'aio-last-seen-version';
/** While the page loads anew after a switch. */
const SWITCHING = 'aio-language-switching';

/** Not lib/bridge.ts: that brings lists with texts along, and they must not be there before the language is. */
const inside = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (inside) return callBackend<T>(command, args);
  return { language: new URLSearchParams(window.location.search).get('language') ?? 'en' } as T;
}

const packs = import.meta.glob<{ default: Pack }>(['./*.json', '!./texts.json', '!./backend.json', '!./same.json']);

/** Loads the texts of a language; the pages may be loaded only after it. */
export async function learn(code: string): Promise<void> {
  const load = packs[`./${code}.json`];
  try {
    speak(code, load ? (await load()).default : {});
  } catch {
    // English is always there.
    speak('en', {});
    return;
  }
  document.documentElement.lang = code;
}

const known = (code: string | null | undefined) => LANGUAGES.find((language) => language.code === code)?.code;

const remembered = (key: string): string | null => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
};

/** The chosen language, or null on the first start of somebody new. */
export async function chosenLanguage(): Promise<string | null> {
  const here = known(remembered(KEY));
  if (here) return here;
  // Who had the app before there was a choice goes on in English.
  const before = remembered(USED_BEFORE) !== null;
  for (let attempt = 0; attempt < 6; attempt += 1) {
    try {
      const { language } = await invoke<AppSettings>('get_settings');
      return known(language) ?? (before ? 'en' : null);
    } catch {
      await new Promise((resolve) => window.setTimeout(resolve, 250 * 2 ** attempt));
    }
  }
  return 'en';
}

export async function keepLanguage(code: string): Promise<void> {
  try {
    localStorage.setItem(KEY, code);
  } catch {
    // The backend remembers it as well.
  }
  await invoke('update_settings', { patch: { language: code } });
  // The bar and its panels speak it, too. Without them the app still does.
  await invoke('widgets_configure', { patch: { language: languageOf(code).widgets } }).catch(() => {});
}

/** Set for the one start that follows a switch. */
export function wasSwitched(): boolean {
  try {
    const was = sessionStorage.getItem(SWITCHING) !== null;
    sessionStorage.removeItem(SWITCHING);
    return was;
  } catch {
    return false;
  }
}

export function markSwitched(): void {
  try {
    sessionStorage.setItem(SWITCHING, '1');
  } catch {
    // Then the usual start is shown.
  }
}
