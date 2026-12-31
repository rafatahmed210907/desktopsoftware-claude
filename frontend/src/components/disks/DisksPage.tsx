import { locale } from '../../lang/say';
import { Clock, HardDrive, RefreshCw, ShieldAlert, Thermometer, Waves } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { formatBytes } from '../../lib/format';
import { RingGauge } from '../ui/RingGauge';
import type { DiskHealth, DiskInfo } from '../../types/metrics';
import { useUiStore } from '../../stores/uiStore';
import { STORE } from '../../lib/edition';
import { AdminBanner } from '../drivers/AdminBanner';
import { useElevated } from '../drivers/hooks';
import { NewSpot } from '../ui/NewMark';
import { DriveTools } from './DriveTools';
import { WindowsChecks } from './WindowsChecks';

const KIND_LABEL: Record<DiskInfo['kind'], string> = {
  ssd: 'SSD',
  hdd: 'HDD',
  removable: 'USB',
  unknown: 'Disk',
};

function healthTone(health: DiskHealth): { label: string; color: string } {
  switch (health.status) {
    case 'good':
      return { label: 'Healthy', color: 'var(--good)' };
    case 'warning':
      return { label: 'Warning', color: 'var(--warn)' };
    case 'critical':
      return { label: 'Critical', color: 'var(--bad)' };
    case 'unknown':
      return { label: 'Unknown', color: 'var(--muted)' };
  }
}

function healthReason(health: DiskHealth): string | null {
  return 'reason' in health ? health.reason : null;
}

function Stat({
  label,
  value,
  tone,
}: {
  label: string;
  value: string;
  tone?: string | undefined;
}) {
  return (
    <div className="flex items-center justify-between gap-3 border-b border-border/40 py-1.5 text-[12px] last:border-b-0">
      <span className="text-muted">{label}</span>
      <span className="numeric" style={tone ? { color: tone } : undefined}>
        {value}
      </span>
    </div>
  );
}

function DiskCard({ disk, elevated }: { disk: DiskInfo; elevated: boolean }) {
  const used = disk.totalBytes > 0 ? (disk.usedBytes / disk.totalBytes) * 100 : 0;
  const health = healthTone(disk.health);
  const reason = healthReason(disk.health);
  const smart = disk.smart;
  const percent = smart?.healthPercent ?? null;
  const ringTone = disk.health.status === 'critical' ? 'bad' : disk.health.status === 'warning' ? 'warn' : disk.health.status === 'good' ? 'good' : 'accent';
  const count = (value: number | null | undefined, warnAbove = 0) =>
    value === null || value === undefined ? null : { text: value.toLocaleString(locale()), tone: value > warnAbove ? 'var(--warn)' : undefined };
  // Only rows the drive actually reported; nothing is shown as a fake zero.
  const rows: { label: string; value: string; tone: string | undefined }[] = [];
  const push = (label: string, value: string | null | undefined, tone?: string) => value !== null && value !== undefined && rows.push({ label, value, tone });
  if (smart) {
    push('Temperature', smart.temperatureC !== null ? `${smart.temperatureC} °C` : null, smart.temperatureC !== null && smart.temperatureC >= 70 ? 'var(--warn)' : undefined);
    push('Power-on hours', smart.powerOnHours !== null ? `${smart.powerOnHours.toLocaleString(locale())} h` : null);
    push('Host reads', smart.dataReadBytes != null ? formatBytes(smart.dataReadBytes) : null);
    push('Host writes', smart.dataWrittenBytes != null ? formatBytes(smart.dataWrittenBytes) : null);
    push('Endurance used', smart.wearPercent !== null ? `${smart.wearPercent}%` : null);
    const reallocated = count(smart.reallocatedSectors);
    push('Reallocated sectors', reallocated?.text, reallocated?.tone);
    const pending = count(smart.pendingSectors);
    push('Pending sectors', pending?.text, pending?.tone);
    const uncorrectable = count(smart.uncorrectableErrors);
    push(smart.source === 'NVMe health log' ? 'Media errors' : 'Uncorrectable sectors', uncorrectable?.text, uncorrectable?.tone);
    push('Read errors', smart.readErrors !== null ? smart.readErrors.toLocaleString(locale()) : null);
    push('Write errors', smart.writeErrors !== null ? smart.writeErrors.toLocaleString(locale()) : null);
    push('Failure prediction', smart.predictFailure === null ? null : smart.predictFailure ? 'Failure predicted' : 'No failure predicted', smart.predictFailure ? 'var(--bad)' : undefined);
  }

  return (
    <section className="panel glass flex flex-col gap-3 p-5" aria-label={`Disk ${disk.mount}`}>
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <div className="flex items-center gap-2">
            <HardDrive size={15} className="shrink-0 text-muted" aria-hidden />
            <h2 className="truncate text-[14px] font-semibold">{disk.mount}</h2>
            <span className="rounded border border-border px-1.5 text-[11px] text-muted">
              {disk.fileSystem || 'unknown fs'}
            </span>
            <span className="rounded border border-border px-1.5 text-[11px] text-muted">
              {KIND_LABEL[disk.kind]}
            </span>
          </div>
          <p className="mt-1 truncate text-[12px] text-muted" title={disk.name}>
            {disk.name}
          </p>
        </div>
        <span className="status-pill shrink-0" style={{ color: health.color }}>
          {health.label}
        </span>
      </div>

      <div>
        <div className="flex items-baseline justify-between text-[12px] text-muted">
          <span className="numeric">{formatBytes(disk.usedBytes)} used</span>
          <span className="numeric">
            {formatBytes(disk.freeBytes)} free of {formatBytes(disk.totalBytes)}
          </span>
        </div>
        <div
          className="mt-1.5 h-1.5 overflow-hidden rounded-full bg-surface-2"
          role="progressbar"
          aria-valuenow={Math.round(used)}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-label={`${disk.mount} used space`}
        >
          <div
            className="h-full rounded-full transition-[width] duration-500"
            style={{ width: `${used}%`, background: used > 90 ? 'var(--bad)' : health.color }}
          />
        </div>
        <p className="mt-1 text-[12px]" style={{ color: health.color }}>
          {reason ?? `${Math.round(used)}% of the volume is in use`}
        </p>
      </div>

      <div className="flex items-center gap-4 border-t border-border pt-3">
        <RingGauge value={percent} size={76} stroke={7} tone={ringTone} label={`${disk.mount} health`}>
          <span className="flex flex-col items-center leading-none">
            <span className="numeric text-[17px] font-bold text-text">{percent !== null ? `${percent}%` : '—'}</span>
            <span className="mt-0.5 text-[9.5px] font-semibold uppercase tracking-wide text-faint">health</span>
          </span>
        </RingGauge>
        <div className="min-w-0 flex-1">
          <p className="text-[15px] font-semibold" style={{ color: health.color }}>
            {health.label}
            {percent !== null && <span className="font-normal text-muted"> · {percent}% life left</span>}
          </p>
          <p className="mt-0.5 text-[11.5px] leading-snug text-muted">
            {smart?.unavailableReason ?? (smart?.source ? `Read from the ${smart.source}.` : 'Health percentage not available.')}
          </p>
        </div>
      </div>

      <div>
        <p className="label-caps mb-1">SMART</p>
        {rows.length > 0 ? (
          <div className="flex flex-col">
            {rows.map((row) => (
              <Stat key={row.label} label={row.label} value={row.value} tone={row.tone} />
            ))}
          </div>
        ) : (
          <p className="flex items-center gap-2 py-2 text-[12px] text-muted">
            <ShieldAlert size={13} aria-hidden />
            No SMART readings for this drive yet.
          </p>
        )}
      </div>
      {!STORE && /^[a-z]:/i.test(disk.mount) && <DriveTools disk={disk} elevated={elevated} />}
    </section>
  );
}

function SkeletonCard() {
  return (
    <div className="panel animate-pulse p-5" aria-hidden>
      <div className="h-4 w-1/3 rounded bg-surface-2" />
      <div className="mt-3 h-3 w-2/3 rounded bg-surface-2" />
      <div className="mt-5 h-1.5 w-full rounded-full bg-surface-2" />
      <div className="mt-6 flex flex-col gap-2">
        <div className="h-3 w-full rounded bg-surface-2" />
        <div className="h-3 w-5/6 rounded bg-surface-2" />
        <div className="h-3 w-4/6 rounded bg-surface-2" />
      </div>
    </div>
  );
}

export function DisksPage() {
  const navigate = useUiStore((s) => s.navigate);
  const elevated = useElevated();
  const [disks, setDisks] = useState<DiskInfo[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    setDisks(null);
    setError(null);
    invoke<DiskInfo[]>('list_disks')
      .then(setDisks)
      .catch((err) => setError(messageOf(err)));
  }, []);

  useEffect(load, [load]);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between gap-3">
        <p className="flex items-center gap-2 text-[13px] text-muted">
          <Waves size={13} aria-hidden />
          Volume capacity plus SMART health counters where Windows exposes them.
        </p>
        <button type="button" className="btn-ghost shrink-0" onClick={load}>
          <RefreshCw size={13} aria-hidden /> Rescan
        </button>
      </div>

      {error && (
        <div role="alert" className="panel p-4 text-[14px]" style={{ borderColor: 'var(--bad)' }}>
          {error}
        </div>
      )}

      {!STORE && elevated === false && <AdminBanner what="Checking and optimizing a drive needs them." rest="Looking works without." />}

      {disks === null && (
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-2 2xl:grid-cols-3">
          <SkeletonCard />
          <SkeletonCard />
          <SkeletonCard />
        </div>
      )}

      {disks?.length === 0 && (
        <div className="panel glass flex min-h-40 items-center justify-center p-8 text-center text-muted">
          No disks reported by Windows.
        </div>
      )}

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2 2xl:grid-cols-3">
        {disks?.map((disk) => (
          <DiskCard key={disk.id} disk={disk} elevated={elevated === true} />
        ))}
      </div>

      <NewSpot id="windowsChecks">
        <WindowsChecks />
      </NewSpot>

      <div className="panel glass flex flex-wrap items-center justify-between gap-3 p-4">
        <p className="text-[13px] text-muted">See which folders and files fill these drives, with a treemap and right-click actions.</p>
        <div className="flex gap-2">
          <button type="button" className="btn btn-secondary" onClick={() => navigate('largefiles')}>
            Find duplicates
          </button>
          <button type="button" className="btn btn-primary" onClick={() => navigate('analyzer')}>
            Open Space analyzer
          </button>
        </div>
      </div>

      <p className="flex items-center gap-4 text-[11px] text-faint">
        <span className="flex items-center gap-1">
          <Thermometer size={11} aria-hidden /> counters may need administrator rights
        </span>
        <span className="flex items-center gap-1">
          <Clock size={11} aria-hidden /> refreshed on demand
        </span>
      </p>
    </div>
  );
}
