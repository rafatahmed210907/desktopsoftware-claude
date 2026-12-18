import { Clock, HardDrive, RefreshCw, ShieldAlert, Thermometer, Waves } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { formatBytes } from '../../lib/format';
import type { DiskHealth, DiskInfo } from '../../types/metrics';
import { useUiStore } from '../../stores/uiStore';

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

function DiskCard({ disk }: { disk: DiskInfo }) {
  const used = disk.totalBytes > 0 ? (disk.usedBytes / disk.totalBytes) * 100 : 0;
  const health = healthTone(disk.health);
  const reason = healthReason(disk.health);
  const smart = disk.smart;
  const wear = smart?.wearPercent ?? null;
  const wearTone = wear === null ? undefined : wear >= 80 ? 'var(--bad)' : wear >= 50 ? 'var(--warn)' : 'var(--good)';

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

      <div className="border-t border-border pt-2">
        <p className="label-caps mb-1">SMART</p>
        {smart && (smart.temperatureC !== null || smart.wearPercent !== null || smart.powerOnHours !== null || smart.readErrors !== null || smart.writeErrors !== null || smart.predictFailure !== null) ? (
          <div className="flex flex-col">
            <Stat
              label="Temperature"
              value={smart.temperatureC !== null ? `${smart.temperatureC} °C` : '—'}
              tone={smart.temperatureC !== null && smart.temperatureC >= 70 ? 'var(--warn)' : undefined}
            />
            <Stat
              label="Wear used"
              value={wear !== null ? `${wear}%` : '—'}
              tone={wearTone}
            />
            <Stat
              label="Power-on hours"
              value={smart.powerOnHours !== null ? `${smart.powerOnHours.toLocaleString()} h` : '—'}
            />
            <Stat
              label="Read errors"
              value={smart.readErrors !== null ? smart.readErrors.toLocaleString() : '—'}
            />
            <Stat
              label="Write errors"
              value={smart.writeErrors !== null ? smart.writeErrors.toLocaleString() : '—'}
            />
            <Stat
              label="Failure prediction"
              value={
                smart.predictFailure === null
                  ? '—'
                  : smart.predictFailure
                    ? 'Failure predicted'
                    : 'No failure predicted'
              }
              tone={smart.predictFailure ? 'var(--bad)' : undefined}
            />
          </div>
        ) : (
          <p className="flex items-center gap-2 py-2 text-[12px] text-muted">
            <ShieldAlert size={13} aria-hidden />
            This drive does not expose SMART counters to Windows.
          </p>
        )}
      </div>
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
  const [disks, setDisks] = useState<DiskInfo[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    setDisks(null);
    setError(null);
    invoke<DiskInfo[]>('list_disks')
      .then(setDisks)
      .catch((err) => setError(String(err)));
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
          <DiskCard key={disk.id} disk={disk} />
        ))}
      </div>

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
