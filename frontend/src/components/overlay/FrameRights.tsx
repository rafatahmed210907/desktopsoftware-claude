import { Copy, Gauge } from 'lucide-react';
import { useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { STORE } from '../../lib/edition';
import { restartAsAdmin } from '../../lib/elevation';
import { messageOf } from '../../lib/errors';
import { notify } from '../../stores/notificationStore';
import { Button } from '../ui/Button';

interface Rights {
  state: 'off' | 'afterSignIn' | 'on';
  /** What an administrator can type to change it. */
  command: string | null;
}

/**
 * Windows tells only administrators, and accounts with one permission, about
 * the frames of a game. Shown while the frame rate is wanted.
 */
export function FrameRights({ wanted, counted }: { wanted: boolean; counted: boolean }) {
  const [rights, setRights] = useState<Rights | null>(null);
  const [elevated, setElevated] = useState(true);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<Rights>('overlay_frame_rights').then(setRights).catch(() => {});
    invoke<boolean>('app_is_elevated').then((value) => setElevated(value === true)).catch(() => {});
  }, []);

  if (!rights || !wanted || (rights.state === 'off' && (elevated || counted))) return null;

  const change = (on: boolean) => {
    setBusy(true);
    invoke<Rights>('overlay_set_frame_rights', { on })
      .then(setRights)
      .catch((error) => notify('high', 'Could not change the permission', messageOf(error)))
      .finally(() => setBusy(false));
  };
  const copy = () => {
    void navigator.clipboard.writeText(rights.command ?? '').then(
      () => notify('low', 'Copied', 'Paste it into Terminal as administrator.'),
      () => notify('high', 'Could not copy', 'The clipboard is not available right now.'),
    );
  };

  const texts = {
    off: {
      title: 'FPS needs one permission',
      body: 'Windows tells only administrators about the frames of a game. Give your account the permission once, sign out of Windows and in again, and FPS works without administrator rights and without any other program.',
    },
    afterSignIn: {
      title: 'Almost done',
      body: 'Sign out of Windows and in again. Then the overlay shows FPS without administrator rights.',
    },
    on: {
      title: 'FPS works without administrator rights',
      body: 'Your account has the permission to count frames.',
    },
  }[rights.state];

  return (
    <div className="flex flex-wrap items-center gap-3 rounded-[var(--r-md)] border px-4 py-3 xl:col-span-12" style={{ borderColor: 'rgb(var(--accent-rgb) / 0.35)', background: 'rgb(var(--accent-rgb) / 0.08)' }}>
      <Gauge size={18} className="shrink-0 text-accent" aria-hidden />
      <div className="min-w-[260px] flex-1 text-[12.5px] text-muted">
        <p className="font-semibold text-text">{texts.title}</p>
        <p>{texts.body}</p>
        {rights.state === 'off' && <p className="mt-1">Every program of your account can then see such events of Windows. You can take it back here at any time.</p>}
        {STORE && rights.state !== 'afterSignIn' && rights.command && (
          <>
            <p className="mt-2">{rights.state === 'off' ? 'Right click the Start button, open Terminal (Admin), paste this and press Enter:' : 'To take it back, paste this into Terminal (Admin):'}</p>
            <code className="mt-1 block select-text break-all rounded-[var(--r-sm)] border border-[var(--border)] px-2 py-1 font-mono text-[11.5px] text-text">{rights.command}</code>
          </>
        )}
      </div>
      {STORE ? (
        rights.state !== 'afterSignIn' && (
          <Button size="sm" icon={Copy} onClick={copy}>
            Copy command
          </Button>
        )
      ) : (
        <div className="flex flex-wrap gap-2">
          {rights.state === 'off' ? (
            <>
              <Button size="sm" variant="primary" loading={busy} onClick={() => change(true)}>
                Give permission
              </Button>
              <Button size="sm" onClick={restartAsAdmin}>
                Restart as administrator
              </Button>
            </>
          ) : (
            <Button size="sm" variant="ghost" loading={busy} onClick={() => change(false)}>
              Take it back
            </Button>
          )}
        </div>
      )}
    </div>
  );
}
