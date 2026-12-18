import { ArrowRight, CheckCircle2, History, RefreshCw } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { formatReleaseDate } from '../../lib/changelog';
import { useSettingsStore } from '../../stores/settingsStore';
import { useUiStore } from '../../stores/uiStore';
import { INSTALL_KIND_LABEL } from '../../types/update';
import type { UpdateChannel, UpdaterInfo, UpdateStatus } from '../../types/update';
import { BentoGrid } from '../ui/Bento';
import { Button } from '../ui/Button';
import { EmptyState, StatusDot } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { SegmentedControl } from '../ui/SegmentedControl';
import { Switch } from '../ui/Switch';
import { UpdateNotes } from './UpdateFlow';
import { useUpdateFlow } from './useUpdateFlow';

function AvailableUpdate({ status, updater }: { status: UpdateStatus; updater: UpdaterInfo | null }) {
  const info = status.available;
  const flow = useUpdateFlow(info, updater);
  if (!info) return null;
  return (
    <GlassCard
      span={12}
      liquid
      eyebrow="Update available"
      title={`Version ${info.version} is available`}
      subtitle={info.publishedAt ? `Released ${formatReleaseDate(info.publishedAt.slice(0, 10))}` : undefined}
      actions={flow.primary}
    >
      <div className="flex flex-col gap-4">
        {flow.status}
        <UpdateNotes info={info} />
      </div>
    </GlassCard>
  );
}

/** Version, update channel, manual check and the available update. */
export function UpdaterPage() {
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  const [updater, setUpdater] = useState<UpdaterInfo | null>(null);
  const [checking, setChecking] = useState(false);
  const settings = useSettingsStore((s) => s.settings);
  const update = useSettingsStore((s) => s.update);
  const navigate = useUiStore((s) => s.navigate);

  const loadInfo = useCallback(() => {
    invoke<UpdaterInfo>('updater_info')
      .then((info) => setUpdater(info ?? null))
      .catch(() => setUpdater(null));
  }, []);

  useEffect(() => {
    loadInfo();
    invoke<UpdateStatus>('updater_status').then(setStatus).catch(() => {});
  }, [loadInfo]);

  const check = async () => {
    setChecking(true);
    try {
      setStatus(await invoke<UpdateStatus>('updater_check'));
    } catch (err) {
      setStatus({ phase: 'idle', detail: `Couldn't check for updates: ${String(err)}`, available: null });
    } finally {
      setChecking(false);
      loadInfo();
    }
  };

  const setChannel = async (channel: UpdateChannel) => {
    setStatus(await invoke<UpdateStatus>('updater_set_channel', { channel }));
    void useSettingsStore.getState().load();
    loadInfo();
  };

  const channel = settings?.updateChannel ?? updater?.channel ?? 'stable';
  const upToDate = status?.available == null && /up to date/i.test(status?.detail ?? '');

  return (
    <BentoGrid>
      <GlassCard span={7} rows={2} className="overflow-hidden">
        <div className="flex items-center gap-4">
          <img src="/app-icon.png" alt="" width={64} height={64} className="shrink-0" style={{ filter: 'drop-shadow(0 8px 20px rgb(var(--accent-rgb) / 0.35))' }} />
          <div className="min-w-0">
            <p className="label-caps">Installed version</p>
            <p className="font-display text-[28px] font-bold leading-tight tracking-tight text-text">{updater?.currentVersion ?? '…'}</p>
            <p className="text-[12.5px] text-muted">{updater ? INSTALL_KIND_LABEL[updater.installKind] : ''}</p>
          </div>
        </div>
        <div className="mt-auto flex flex-wrap items-center gap-3 pt-4">
          <Button variant="primary" icon={RefreshCw} loading={checking} onClick={() => void check()} disabled={channel === 'off'}>
            Check for updates
          </Button>
          <Button variant="ghost" icon={History} trailingIcon={ArrowRight} onClick={() => navigate('changelog')}>
            Changelog
          </Button>
          {status?.detail && !status.available && (
            <span className="flex items-center gap-1.5 text-[12.5px] text-muted" aria-live="polite">
              {upToDate && <CheckCircle2 size={14} className="text-good" aria-hidden />}
              {status.detail}
            </span>
          )}
        </div>
      </GlassCard>

      <GlassCard span={5} rows={2} eyebrow="Preferences" title="How updates arrive">
        <div className="flex flex-col divide-y divide-[var(--border)]">
          <div className="flex items-center justify-between gap-3 py-2.5">
            <div>
              <p className="text-[13px] font-medium text-text">Channel</p>
              <p className="text-[11.5px] text-muted">Beta also gets early releases</p>
            </div>
            <SegmentedControl
              label="Update channel"
              size="sm"
              value={channel}
              onChange={(next) => void setChannel(next)}
              options={[
                { value: 'stable', label: 'Stable' },
                { value: 'beta', label: 'Beta' },
                { value: 'off', label: 'Off' },
              ]}
            />
          </div>
          <div className="flex items-center justify-between gap-3 py-2.5">
            <div>
              <p className="text-[13px] font-medium text-text">Check when the app opens</p>
              <p className="text-[11.5px] text-muted">Offers new versions with a Skip for now option</p>
            </div>
            <Switch
              label="Check for updates when the app opens"
              checked={settings?.autoCheckUpdates ?? true}
              disabled={channel === 'off'}
              onChange={() => void update({ autoCheckUpdates: !(settings?.autoCheckUpdates ?? true) })}
            />
          </div>
          <div className="flex items-center justify-between gap-3 py-2.5">
            <p className="text-[13px] font-medium text-text">Verified downloads</p>
            <StatusDot tone={updater?.signingConfigured ? 'good' : 'warn'}>{updater?.signingConfigured ? 'Signed (Ed25519)' : 'Not configured'}</StatusDot>
          </div>
          {settings?.skippedVersion && (
            <div className="flex items-center justify-between gap-3 py-2.5">
              <p className="text-[12.5px] text-muted">Skipping version {settings.skippedVersion}</p>
              <Button size="sm" variant="ghost" onClick={() => void update({ skippedVersion: '' })}>
                Stop skipping
              </Button>
            </div>
          )}
        </div>
      </GlassCard>

      {status?.available ? (
        <AvailableUpdate key={status.available.version} status={status} updater={updater} />
      ) : (
        <GlassCard span={12}>
          <EmptyState
            icon={CheckCircle2}
            title={channel === 'off' ? 'Update checks are off' : 'No update waiting'}
            description={channel === 'off' ? 'Turn the channel back on to hear about new versions.' : 'Press Check for updates, or let the app check when it opens.'}
          />
        </GlassCard>
      )}
    </BentoGrid>
  );
}
