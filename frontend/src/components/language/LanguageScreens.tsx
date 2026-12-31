import { Check, X } from 'lucide-react';
import { useState } from 'react';
import { LANGUAGES, languageOf, languageOfWindows } from '../../lang/languages';
import { cn } from '../../lib/cn';

async function closeWindow() {
  if (!('__TAURI_INTERNALS__' in window)) return;
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  await getCurrentWindow().close();
}

/** The first start of somebody new: before any page, in the language of Windows. */
export function ChooseLanguage({ onChoose }: { onChoose: (code: string) => void }) {
  const [code, setCode] = useState(() => languageOfWindows().code);
  const chosen = languageOf(code);
  return (
    <div className="relative flex h-full flex-col" lang={code}>
      <div className="app-backdrop" aria-hidden />
      <header data-tauri-drag-region className="relative z-10 flex h-11 shrink-0 items-center justify-end">
        <button type="button" aria-label="Close" onClick={() => void closeWindow()} className="grid h-11 w-12 place-items-center text-muted transition-colors hover:bg-bad hover:text-[var(--hud-white)]">
          <X size={15} aria-hidden />
        </button>
      </header>
      <main className="relative z-10 flex min-h-0 flex-1 flex-col items-center overflow-auto px-6 pb-10">
        <div className="my-auto flex w-full max-w-[620px] flex-col items-center gap-6">
          <img src="/app-icon.png" alt="" width={64} height={64} />
          <div className="text-center" aria-live="polite">
            <h1 className="font-display text-[24px] font-semibold text-text">{chosen.choose}</h1>
            <p className="mt-1.5 text-[13px] text-muted">{chosen.later}</p>
          </div>
          <div role="radiogroup" aria-label={chosen.choose} className="grid w-full grid-cols-2 gap-2.5 sm:grid-cols-3">
            {LANGUAGES.map((language) => {
              const on = language.code === code;
              return (
                <button
                  key={language.code} type="button" role="radio" aria-checked={on} lang={language.code} onClick={() => setCode(language.code)} onDoubleClick={() => onChoose(language.code)}
                  className={cn('panel glass flex h-14 items-center justify-between gap-2 px-4 text-left text-[14px] font-medium transition-colors', on ? 'text-text' : 'text-muted hover:text-text')}
                  style={on ? { boxShadow: '0 0 0 2px var(--accent)' } : undefined}
                >
                  {language.name}
                  {on && <Check size={16} className="shrink-0 text-accent" aria-hidden />}
                </button>
              );
            })}
          </div>
          <button type="button" className="btn-primary min-w-[180px]" onClick={() => onChoose(code)}>{chosen.go}</button>
        </div>
      </main>
    </div>
  );
}

/** Over everything while the texts of another language are loaded. */
export function SwitchingLanguage({ code }: { code: string }) {
  return (
    <div role="status" aria-live="polite" lang={code} className="fixed inset-0 z-[200] flex flex-col items-center justify-center gap-5" style={{ background: 'var(--bg)' }}>
      <div className="app-backdrop" aria-hidden />
      <img src="/app-icon.png" alt="" width={72} height={72} className="relative" />
      <p className="relative text-[14px] font-medium text-text">{languageOf(code).switching}</p>
      <div className="relative h-1 w-40 overflow-hidden rounded-full" style={{ background: 'var(--track)' }}>
        <div className="h-full w-1/3 animate-shimmer rounded-full bg-accent" />
      </div>
    </div>
  );
}
