import { Plus, X } from 'lucide-react';
import { useState } from 'react';
import { invoke } from '../../lib/bridge';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { Button } from '../ui/Button';

const fileOf = (path: string) => path.split('\\').at(-1) ?? path;

/** Browsers of the user's own for the download ring. Only those that tell how far they are can be added. */
export function OwnLoaders({ options, disabled }: { options: WidgetOptions; disabled?: boolean }) {
  const apply = useWidgetsStore((s) => s.apply);
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const all = options.downloadsOwn;
  const add = async () => {
    setSaid(null);
    setBusy(true);
    try {
      const found = await invoke<{ path: string; follows: boolean } | null>('widgets_choose_loader');
      if (!found) return;
      const name = fileOf(found.path);
      if (!found.follows) setSaid(`${name} doesn’t tell other programs how far a download is, so it can’t have a ring. Browsers based on Chromium or Firefox do, once they have been opened.`);
      else if (!all.some((path) => path.toLowerCase() === found.path.toLowerCase())) apply({ downloadsOwn: [...all, found.path], downloadsRing: true });
    } catch (reason) {
      setSaid(String(reason));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="flex flex-col gap-2">
      <p className="text-[11.5px] leading-snug text-muted">Choose the program file of another browser, such as Vivaldi or LibreWolf. The app checks whether it can read its progress. For files in your Downloads folder.</p>
      {all.length > 0 && (
        <ul aria-label="Other browsers with a ring">
          {all.map((path) => (
            <li key={path} className="flex items-center gap-3 border-t border-border py-2">
              <div className="min-w-0 flex-1">
                <p className="text-[13px] font-medium text-text" translate="no">{fileOf(path)}</p>
                <p className="truncate text-[11.5px] text-muted" translate="no" title={path}>{path}</p>
              </div>
              <Button size="sm" variant="ghost" icon={X} disabled={disabled} onClick={() => apply({ downloadsOwn: all.filter((other) => other !== path) })} aria-label={`Remove ${fileOf(path)}`}>Remove</Button>
            </li>
          ))}
        </ul>
      )}
      <div><Button size="sm" variant="secondary" icon={Plus} disabled={disabled || busy} onClick={() => void add()}>Add a browser</Button></div>
      {said && <p role="status" className="text-[11.5px] leading-snug text-warn">{said}</p>}
    </div>
  );
}
