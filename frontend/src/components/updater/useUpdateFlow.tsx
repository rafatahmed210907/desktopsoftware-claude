import { Download, ExternalLink, RotateCw, ShieldAlert, Sparkles } from 'lucide-react';
import { useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { formatBytes } from '../../lib/format';
import { openLink } from '../../lib/links';
import { RELEASES_URL } from '../../types/update';
import type { UpdateInfo, UpdaterInfo, UpdateStatus } from '../../types/update';
import { Button } from '../ui/Button';
import { ProgressBar } from '../ui/Display';

/** Download size the user will actually fetch for this kind of install. */
export function downloadSize(info: UpdateInfo, updater: UpdaterInfo | null): number {
  if (info.small?.size && updater?.updaterAvailable && updater.signingConfigured && updater.installKind !== 'standalone') return info.small.size;
  return updater?.installKind === 'installed' && info.installer ? info.installer.size : info.assetSize;
}

type Step = 'offer' | 'downloading' | 'ready';

/**
 * The download → install buttons shared by the startup prompt and the
 * Updates page. Unsigned builds never offer an install: they point to
 * the release page instead.
 */
export function useUpdateFlow(info: UpdateInfo | null, updater: UpdaterInfo | null) {
  const [step, setStep] = useState<Step>(updater?.staged ? 'ready' : 'offer');
  const [error, setError] = useState<string | null>(null);

  const download = async () => {
    setStep('downloading');
    setError(null);
    try {
      const status = await invoke<UpdateStatus>('updater_download');
      setStep(status.phase === 'ready' ? 'ready' : 'offer');
    } catch (err) {
      setError(messageOf(err));
      setStep('offer');
    }
  };

  // Utility Updater: downloads, verifies, installs and reopens the app.
  const launchUpdater = async () => {
    setError(null);
    setStep('downloading');
    try {
      await invoke('updater_launch');
    } catch (err) {
      setError(messageOf(err));
      setStep('offer');
    }
  };

  const install = async () => {
    setError(null);
    try {
      await invoke('updater_install');
    } catch (err) {
      setError(messageOf(err));
    }
  };

  const signed = updater?.signingConfigured === true;
  const viaUpdater = signed && updater?.updaterAvailable === true;
  const size = info ? downloadSize(info, updater) : 0;

  const status = (
    <>
      {!signed && (
        <p className="callout callout-warn flex gap-2 text-[12.5px] text-text">
          <ShieldAlert size={15} className="mt-0.5 shrink-0 text-warn" aria-hidden />
          No signing key is configured in this build, so it can't verify downloads and won't install them. Get the new version from the release page instead.
        </p>
      )}
      {viaUpdater && step === 'offer' && (
        <p className="text-[12px] text-muted">Utility Updater downloads and verifies the new version, installs it and reopens the app. It takes about a minute.</p>
      )}
      {step === 'downloading' && !viaUpdater && (
        <div className="flex flex-col gap-1.5" aria-live="polite">
          <ProgressBar value={null} tone="accent" label="Downloading update" />
          <p className="text-[11.5px] text-muted">Downloading {formatBytes(size)} and checking its signature…</p>
        </div>
      )}
      {step === 'ready' && (
        <p className="callout callout-good text-[12.5px] text-text">
          Downloaded and verified.{' '}
          {updater?.installKind === 'installed' ? 'Setup will update the app and reopen it.' : 'The app restarts into the new version.'}
        </p>
      )}
      {error && (
        <p className="callout callout-bad text-[12.5px] text-text" role="alert">
          {error}
        </p>
      )}
    </>
  );

  const primary = !signed ? (
    <Button variant="primary" icon={ExternalLink} onClick={() => openLink(RELEASES_URL)}>
      Open release page
    </Button>
  ) : viaUpdater ? (
    <Button variant="primary" icon={Sparkles} loading={step === 'downloading'} onClick={() => void launchUpdater()}>
      Update now{size ? ` (${formatBytes(size)})` : ''}
    </Button>
  ) : step === 'ready' ? (
    <Button variant="primary" icon={RotateCw} onClick={() => void install()}>
      Restart to update
    </Button>
  ) : (
    <Button variant="primary" icon={Download} loading={step === 'downloading'} onClick={() => void download()}>
      Download and install{size ? ` (${formatBytes(size)})` : ''}
    </Button>
  );

  return { status, primary, busy: step === 'downloading' };
}
