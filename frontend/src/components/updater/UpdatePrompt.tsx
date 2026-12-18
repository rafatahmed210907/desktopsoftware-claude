import { useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { formatReleaseDate } from '../../lib/changelog';
import { useSettingsStore } from '../../stores/settingsStore';
import type { UpdateInfo, UpdaterInfo, UpdateStatus } from '../../types/update';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';
import { UpdateNotes } from './UpdateFlow';
import { useUpdateFlow } from './useUpdateFlow';

const CHECK_DELAY_MS = 4000;

function PromptBody({ info, updater, onClose }: { info: UpdateInfo; updater: UpdaterInfo; onClose: () => void }) {
  const update = useSettingsStore((s) => s.update);
  const flow = useUpdateFlow(info, updater);
  return (
    <Dialog
      open
      onClose={onClose}
      busy={flow.busy}
      width="lg"
      title={`Version ${info.version} is available`}
      description={`You have ${updater.currentVersion}.${info.publishedAt ? ` Released ${formatReleaseDate(info.publishedAt.slice(0, 10))}.` : ''}`}
      footer={
        <>
          <Button
            variant="ghost"
            size="sm"
            className="mr-auto"
            disabled={flow.busy}
            onClick={() => {
              void update({ skippedVersion: info.version });
              onClose();
            }}
          >
            Skip this version
          </Button>
          <Button variant="secondary" onClick={onClose} disabled={flow.busy}>
            Skip for now
          </Button>
          {flow.primary}
        </>
      }
    >
      <div className="flex flex-col gap-4">
        {flow.status}
        <div className="max-h-[42vh] overflow-y-auto rounded-[var(--r-md)] p-4" style={{ background: 'var(--surface-sunken)' }}>
          <UpdateNotes info={info} />
        </div>
      </div>
    </Dialog>
  );
}

/**
 * Checks GitHub a few seconds after launch and offers a newer version:
 * Download and install, Skip for now (asks again next launch) or Skip
 * this version (until a newer one ships).
 */
export function UpdatePrompt() {
  const loaded = useSettingsStore((s) => s.settings !== null);
  const [offer, setOffer] = useState<{ info: UpdateInfo; updater: UpdaterInfo } | null>(null);

  // Runs once settings are loaded. The timer is the only thing to undo, so
  // StrictMode's mount/unmount/mount simply restarts it.
  useEffect(() => {
    if (!loaded) return;
    const timer = window.setTimeout(() => {
      const settings = useSettingsStore.getState().settings;
      if (!settings?.autoCheckUpdates || settings.updateChannel === 'off') return;
      void Promise.all([invoke<UpdateStatus>('updater_check'), invoke<UpdaterInfo>('updater_info')])
        .then(([status, updater]) => {
          const info = status.available;
          if (info && info.version !== settings.skippedVersion) setOffer({ info, updater });
        })
        .catch(() => {});
    }, CHECK_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [loaded]);

  if (!offer) return null;
  return <PromptBody info={offer.info} updater={offer.updater} onClose={() => setOffer(null)} />;
}
