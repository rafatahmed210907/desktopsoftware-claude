import { Download, RefreshCw } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { notify } from '../../stores/notificationStore';
import type { UpdateChannel, UpdateStatus } from '../../types/maintenance';

/**
 * Update screen. Checks are read-only: no button here can install an asset.
 * Installation requires a signed download and a separate, explicit flow.
 */
export function UpdaterPage() {
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  const [channel, setChannel] = useState<UpdateChannel>('stable');
  const [signed, setSigned] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<boolean>('updater_signing_configured').then(setSigned).catch(() => setSigned(false));
    invoke<UpdateStatus>('updater_status').then(setStatus).catch(() => {});
  }, []);

  const check = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      setStatus(await invoke<UpdateStatus>('updater_check'));
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }, []);

  const changeChannel = async (next: UpdateChannel) => {
    setChannel(next);
    setStatus(await invoke<UpdateStatus>('updater_set_channel', { channel: next }));
  };

  const download = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      const next = await invoke<UpdateStatus>('updater_download');
      setStatus(next);
      notify('medium', 'Update downloaded', 'Restart the app to finish the update.');
    } catch (err) {
      setError(String(err));
      notify('high', 'Update download failed', String(err));
    } finally {
      setBusy(false);
    }
  }, []);

  return (
    <div className="flex max-w-3xl flex-col gap-4">
      <section className="panel glass p-5" aria-label="Update settings">
        <h1 className="text-lg font-semibold">Updates</h1>
        <p className="mt-1 text-[14px] text-muted">
          Checks are performed against signed GitHub Releases. Nothing is downloaded or installed
          automatically.
        </p>
        <div className="mt-4 flex flex-wrap items-center gap-2">
          {(['stable', 'beta', 'off'] as const).map((option) => (
            <button
              key={option}
              type="button"
              aria-pressed={channel === option}
              onClick={() => changeChannel(option)}
              className={`rounded-full border px-3 py-1 text-[13px] capitalize ${
                channel === option ? 'border-transparent text-[color:var(--on-accent)]' : 'border-border text-muted hover:bg-surface-2'
              }`}
              style={channel === option ? { background: 'var(--accent)' } : undefined}
            >
              {option}
            </button>
          ))}
          <button
            type="button"
            onClick={check}
            disabled={busy || channel === 'off'}
            className="ml-auto flex items-center gap-2 rounded-lg px-3 py-1.5 text-[14px] disabled:opacity-50"
            style={{ background: 'var(--surface-2)' }}
          >
            <RefreshCw size={14} className={busy ? 'animate-spin' : ''} aria-hidden />
            {busy ? 'Checking…' : 'Check for updates'}
          </button>
        </div>
      </section>

      {error && (
        <div role="alert" className="panel border p-4 text-[14px]" style={{ borderColor: 'var(--bad)' }}>
          {error}
        </div>
      )}

      <section className="panel glass p-5" aria-label="Update status" aria-live="polite">
        {status === null ? (
          <p className="text-[14px] text-muted">No update check has run yet.</p>
        ) : status.available ? (
          <div className="flex flex-col gap-3">
            <h2 className="font-semibold">Version {status.available.version} is available</h2>
            <pre className="max-h-48 overflow-auto whitespace-pre-wrap rounded-lg bg-surface-2 p-3 text-[13px] text-muted">
              {status.available.notes || 'No release notes provided.'}
            </pre>
            <p className="flex items-center gap-2 text-[13px]" style={{ color: signed ? 'var(--good)' : 'var(--warn)' }}>
              <Download size={14} aria-hidden />
              {signed
                ? 'Downloads are verified against the signed checksums before anything is installed.'
                : 'No signing key is configured in this build - installing updates is disabled.'}
            </p>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                className="btn-primary glow-sm disabled:opacity-50"
                disabled={busy || !signed || status.detail.startsWith('Update ')}
                onClick={download}
              >
                <Download size={14} aria-hidden />
                {busy ? 'Downloading…' : status.detail.startsWith('Update ') ? 'Downloaded' : 'Download update'}
              </button>
              {status.detail.startsWith('Update ') && (
                <button type="button" className="btn-ghost" onClick={() => void invoke('app_restart')}>
                  <RefreshCw size={13} aria-hidden /> Restart to finish
                </button>
              )}
              <a
                href={`https://github.com/rafatahmed210907/desktopsoftware-claude/releases/tag/v${status.available.version}`}
                target="_blank"
                rel="noreferrer"
                className="text-[13px] text-muted underline-offset-2 hover:text-text hover:underline"
              >
                Release notes
              </a>
            </div>
            <p className="text-[12px] text-muted">{status.detail}</p>
          </div>
        ) : (
          <p className="text-[14px] text-muted">{status.detail || 'No update information.'}</p>
        )}
      </section>
    </div>
  );
}
