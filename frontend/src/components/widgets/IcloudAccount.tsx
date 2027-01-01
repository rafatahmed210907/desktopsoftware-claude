import { Cloud, LogOut } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { FormEvent } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import type { IcloudAccount as Account } from '../../types/widgets';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { Switch } from '../ui/Switch';

/** What Apple wants next. */
type Step = 'password' | 'code' | 'key';

/**
 * The Apple Account whose calendar, reminders and notes the widgets show. The
 * password is handed over once and forgotten here at the same moment.
 */
export function IcloudAccount() {
  const [now, setNow] = useState<Account | null>(null);
  const [step, setStep] = useState<Step>('password');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [code, setCode] = useState('');
  const [busy, setBusy] = useState(false);
  const [asks, setAsks] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let here = true;
    invoke<Account>('widgets_icloud').then((account) => here && setNow(account), (failure: unknown) => here && setError(messageOf(failure)));
    return () => {
      here = false;
      // Who leaves the page in the middle of it starts again.
      void invoke('widgets_icloud_cancel').catch(() => undefined);
    };
  }, []);

  const run = async (work: () => Promise<unknown>) => {
    setBusy(true);
    setError(null);
    try {
      await work();
    } catch (failure) {
      setError(messageOf(failure));
    } finally {
      setBusy(false);
    }
  };
  const look = async () => setNow(await invoke<Account>('widgets_icloud'));
  const next = async (command: string, args?: Record<string, unknown>) => {
    const wanted = await invoke<'code' | 'key' | 'done'>(command, args);
    setCode('');
    if (wanted !== 'done') {
      setStep(wanted);
      return;
    }
    setStep('password');
    setEmail('');
    await look();
  };
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (step === 'password') {
      setPassword('');
      void run(() => next('widgets_icloud_sign_in', { account: email.trim(), password }));
    } else if (step === 'code') void run(() => next('widgets_icloud_code', { code }));
    else void run(() => next('widgets_icloud_key'));
  };
  const cancel = () => {
    setStep('password');
    setCode('');
    setError(null);
    void invoke('widgets_icloud_cancel').catch(() => undefined);
  };
  const show = async (on: boolean) => {
    await invoke('widgets_icloud_show', { on });
    await look();
  };
  const signOut = async () => {
    try {
      await invoke('widgets_icloud_sign_out');
    } finally {
      setAsks(false);
      await look();
    }
  };

  const problem = error && <p role="alert" className="text-[11.5px] leading-snug text-bad">{error}</p>;
  if (!now) return problem || null;
  if (!now.available) return <p className="text-[12px] text-muted">This version of the app comes without iCloud.</p>;

  if (now.account && !now.ended) {
    return (
      <div className="flex flex-col gap-2.5">
        <div className="flex flex-wrap items-center gap-3">
          <Cloud size={16} className="text-accent" aria-hidden />
          <span className="min-w-0 flex-1 truncate text-[12.5px] font-medium text-text" translate="no">{now.account}</span>
          <Button size="sm" variant="secondary" icon={LogOut} disabled={busy} onClick={() => setAsks(true)}>Sign out</Button>
        </div>
        <div className="flex items-center justify-between gap-3">
          <p className="text-[12.5px] text-text">Show in the widgets</p>
          <Switch label="Show in the widgets" checked={now.on} disabled={busy} onChange={() => void run(() => show(!now.on))} />
        </div>
        <p className="text-[11.5px] leading-snug text-muted">If your iPhone asks to allow access to iCloud data on the web, allow it. Your calendar, reminders and notes appear after about a minute.</p>
        {problem}
        <ConfirmDialog
          open={asks} title="Sign out of iCloud?" confirmLabel="Sign out" busy={busy}
          body="The widgets no longer show your Apple calendar, reminders and notes. Everything stays in iCloud."
          onCancel={() => setAsks(false)} onConfirm={() => void run(signOut)}
        />
      </div>
    );
  }

  return (
    <form className="flex flex-col gap-2" onSubmit={submit}>
      {now.ended && step === 'password' && <p className="text-[12px] text-warn">Apple wants you to sign in again.</p>}
      {step === 'password' && (
        <>
          <div className="flex flex-wrap gap-2">
            <input className="field min-w-0 flex-1" type="email" autoComplete="username" spellCheck={false} placeholder="Email of your Apple Account" aria-label="Email of your Apple Account" value={email} disabled={busy} onChange={(event) => setEmail(event.target.value)} />
            <input className="field min-w-0 flex-1" type="password" autoComplete="off" placeholder="Password" aria-label="Password" value={password} disabled={busy} onChange={(event) => setPassword(event.target.value)} />
            <Button type="submit" size="sm" variant="primary" loading={busy} disabled={!email.includes('@') || password === ''}>Sign in</Button>
          </div>
          <p className="text-[11.5px] leading-snug text-muted">Your password goes to Apple and is never saved. Apple then sends a code to your iPhone.</p>
        </>
      )}
      {step === 'code' && (
        <>
          <p className="text-[12px] text-text">Enter the code that Apple shows on your other devices.</p>
          <div className="flex flex-wrap items-center gap-2">
            <input className="field tabular w-32" inputMode="numeric" autoComplete="one-time-code" maxLength={7} autoFocus aria-label="Six-digit code" value={code} disabled={busy} onChange={(event) => setCode(event.target.value.replace(/[^\d ]/g, ''))} />
            <Button type="submit" size="sm" variant="primary" loading={busy} disabled={code.replace(/ /g, '').length !== 6}>Continue</Button>
            <Button size="sm" variant="secondary" disabled={busy} onClick={() => void run(() => next('widgets_icloud_code', { code: '' }))}>Send another code</Button>
            <Button size="sm" variant="ghost" onClick={cancel}>Cancel</Button>
          </div>
        </>
      )}
      {step === 'key' && (
        <>
          <p className="text-[12px] text-text">Choose Continue, then touch your security key.</p>
          <div className="flex gap-2">
            <Button type="submit" size="sm" variant="primary" loading={busy}>Continue</Button>
            <Button size="sm" variant="ghost" onClick={cancel}>Cancel</Button>
          </div>
        </>
      )}
      {problem}
    </form>
  );
}
