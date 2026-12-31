/** The languages of the app, each in its own words: these are read before a language is chosen. */
export interface Language {
  code: string;
  /** What it calls itself. */
  name: string;
  /** The same language in the widgets, which have more of them. */
  widgets: string;
  choose: string;
  later: string;
  go: string;
  switching: string;
}

export const LANGUAGES: Language[] = [
  { code: 'en', name: 'English', widgets: 'en', choose: 'Choose your language', later: 'You can change it any time in Settings.', go: 'Continue', switching: 'Switching to English…' },
  { code: 'fr', name: 'Français', widgets: 'fr', choose: 'Choisissez votre langue', later: 'Vous pourrez la changer à tout moment dans les paramètres.', go: 'Continuer', switching: 'Passage au français…' },
  { code: 'es', name: 'Español', widgets: 'es', choose: 'Elige tu idioma', later: 'Puedes cambiarlo cuando quieras en Configuración.', go: 'Continuar', switching: 'Cambiando a español…' },
  { code: 'de', name: 'Deutsch', widgets: 'de', choose: 'Wähle deine Sprache', later: 'Du kannst sie jederzeit in den Einstellungen ändern.', go: 'Weiter', switching: 'Wechsel zu Deutsch…' },
  { code: 'it', name: 'Italiano', widgets: 'it', choose: 'Scegli la tua lingua', later: 'Puoi cambiarla in qualsiasi momento nelle impostazioni.', go: 'Continua', switching: 'Passaggio all’italiano…' },
  { code: 'pt', name: 'Português (Brasil)', widgets: 'pt', choose: 'Escolha seu idioma', later: 'Você pode mudar quando quiser nas Configurações.', go: 'Continuar', switching: 'Mudando para português…' },
  { code: 'ja', name: '日本語', widgets: 'ja', choose: '言語を選択してください', later: '言語は設定でいつでも変更できます。', go: '続ける', switching: '日本語に切り替えています…' },
  { code: 'ko', name: '한국어', widgets: 'ko', choose: '언어를 선택하세요', later: '설정에서 언제든지 바꿀 수 있습니다.', go: '계속', switching: '한국어로 전환하는 중…' },
  { code: 'zh-CN', name: '简体中文', widgets: 'zh-cn', choose: '选择你的语言', later: '你可以随时在“设置”中更改。', go: '继续', switching: '正在切换到简体中文…' },
];

export const languageOf = (code: string): Language => LANGUAGES.find((language) => language.code === code) ?? LANGUAGES[0]!;

/** The one that fits the languages of Windows, English if there is none. */
export function languageOfWindows(wished: readonly string[] = navigator.languages): Language {
  for (const wish of wished) {
    const [main, ...rest] = wish.toLowerCase().split('-');
    // Traditional Chinese is another script; English is read more easily than the wrong one.
    if (main === 'zh' && rest.some((part) => ['tw', 'hk', 'mo', 'hant'].includes(part))) continue;
    const found = LANGUAGES.find(({ code }) => code.toLowerCase().split('-')[0] === main);
    if (found) return found;
  }
  return LANGUAGES[0]!;
}
