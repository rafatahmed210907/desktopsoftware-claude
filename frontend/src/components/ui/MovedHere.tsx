import { ArrowRight, MapPin, X } from 'lucide-react';
import { useMemo } from 'react';
import { goToChange } from '../../lib/goToChange';
import { useMoved } from '../../stores/moved';
import type { ViewId } from '../../types/models';
import { placeName } from '../app-shell/routes';
import { Button, IconButton } from './Button';

/** On the page where something was before: where it is now. It goes once it has been used or closed. */
export function MovedHere({ view }: { view: ViewId }) {
  const open = useMoved((s) => s.open);
  const done = useMoved((s) => s.done);
  const mine = useMemo(() => open.filter((item) => item.from === view), [open, view]);
  if (mine.length === 0) return null;
  return (
    <ul aria-label="Moved from this page" className="flex flex-col gap-2">
      {mine.map((item) => (
        <li key={item.id} className="flex flex-wrap items-center gap-3 rounded-[14px] px-4 py-2.5" style={{ background: 'rgb(var(--accent-rgb) / 0.1)' }}>
          <MapPin size={15} className="shrink-0 text-accent" aria-hidden />
          <p className="min-w-0 flex-1 text-[12.5px] text-text">
            “{item.title}” has moved. It is under {placeName(item.to.view)} now.
          </p>
          <Button
            size="sm" variant="secondary" trailingIcon={ArrowRight}
            onClick={() => {
              done([item.id]);
              goToChange(item.to);
            }}
          >
            Show me
          </Button>
          <IconButton icon={X} label={`Close: ${item.title}`} onClick={() => done([item.id])} />
        </li>
      ))}
    </ul>
  );
}
