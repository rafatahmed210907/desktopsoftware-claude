import { ArrowRight, PartyPopper } from 'lucide-react';
import { useEffect, useState } from 'react';
import { CHANGELOG } from '../../data/changelog';
import { useUiStore } from '../../stores/uiStore';
import { ReleaseSections } from '../changelog/ChangelogPage';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';

const SEEN_KEY = 'aio-last-seen-version';

/** After an update, shows that version's changelog once. */
export function WhatsNew({ version }: { version: string }) {
  const [open, setOpen] = useState(false);
  const navigate = useUiStore((s) => s.navigate);
  const release = CHANGELOG.find((entry) => entry.version === version);

  useEffect(() => {
    const seen = localStorage.getItem(SEEN_KEY);
    localStorage.setItem(SEEN_KEY, version);
    // First run: nothing to compare against, so no dialog.
    if (seen && seen !== version && release) setOpen(true);
  }, [version, release]);

  if (!release) return null;
  return (
    <Dialog
      open={open}
      onClose={() => setOpen(false)}
      width="lg"
      title={
        <span className="flex items-center gap-2">
          <PartyPopper size={18} className="text-accent" aria-hidden /> Updated to {version}
        </span>
      }
      description="Here's what changed since your last version."
      footer={
        <>
          <Button
            variant="ghost"
            trailingIcon={ArrowRight}
            onClick={() => {
              setOpen(false);
              navigate('changelog');
            }}
          >
            Full changelog
          </Button>
          <Button variant="primary" onClick={() => setOpen(false)}>
            Got it
          </Button>
        </>
      }
    >
      <div className="max-h-[50vh] overflow-y-auto pb-1">
        <ReleaseSections release={release} />
      </div>
    </Dialog>
  );
}
