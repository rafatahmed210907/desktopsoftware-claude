import { useState } from 'react';
import { createPortal } from 'react-dom';
import { keepLanguage, learn, markSwitched } from '../../lang/choice';
import { LANGUAGES } from '../../lang/languages';
import { language } from '../../lang/say';
import { messageOf } from '../../lib/errors';
import { hasNothingToDo } from '../../lib/letGo';
import { placeNow } from '../../lib/place';
import { notify } from '../../stores/notificationStore';
import { SwitchingLanguage } from '../language/LanguageScreens';

/** Long enough to be read, not longer than that. */
const AT_LEAST_MS = 900;

export function LanguageSelect() {
  const [next, setNext] = useState<string | null>(null);
  const change = async (code: string) => {
    if (code === language()) return;
    if (!hasNothingToDo()) {
      notify('medium', 'Something is still running or not saved', 'Change the language when it is done.');
      return;
    }
    setNext(code);
    const shown = new Promise((resolve) => window.setTimeout(resolve, AT_LEAST_MS));
    try {
      await keepLanguage(code);
      await Promise.all([learn(code), shown]);
    } catch (error) {
      setNext(null);
      notify('high', 'Could not change the language', messageOf(error));
      return;
    }
    // The pages are built with their texts, so they start anew, at the same place.
    markSwitched();
    window.location.hash = placeNow('settings');
    window.location.reload();
  };
  return (
    <>
      <select className="field w-52" aria-label="Language" value={next ?? language()} disabled={next !== null} onChange={(event) => void change(event.target.value)}>
        {LANGUAGES.map(({ code, name }) => <option key={code} value={code} lang={code}>{name}</option>)}
      </select>
      {next && createPortal(<SwitchingLanguage code={next} />, document.body)}
    </>
  );
}
