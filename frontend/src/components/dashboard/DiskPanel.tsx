import { useEffect, useState } from 'react';
import { formatBytes } from '../../lib/format';
import { invoke } from '../../lib/bridge';
import type { DiskHealth, DiskInfo } from '../../types/metrics';

function healthLabel(health: DiskHealth): { text: string; tone: string } {
  switch (health.status) {
    case 'good':
      return { text: 'Healthy', tone: 'var(--good)' };
    case 'warning':
      return { text: `Warning: ${health.reason}`, tone: 'var(--warn)' };
    case 'critical':
      return { text: `Critical: ${health.reason}`, tone: 'var(--bad)' };
    case 'unknown':
      return { text: `Health unknown: ${health.reason}`, tone: 'var(--muted)' };
  }
}

export function DiskPanel() {
  const [disks, setDisks] = useState<DiskInfo[] | null>(null);

  useEffect(() => {
    invoke<DiskInfo[]>('list_disks')
      .then(setDisks)
      .catch(() => setDisks([]));
  }, []);

  return (
    <section className="panel glass p-5" aria-label="Disks">
      <div className="mb-4 flex items-center justify-between">
        <h2 className="marker text-[12px] font-medium uppercase tracking-[0.12em] text-muted">
          Disks
        </h2>
        <span className="label-caps">storage</span>
      </div>
      {disks === null && <p className="text-[14px] text-muted">Scanning…</p>}
      {disks?.length === 0 && <p className="text-[14px] text-muted">No disks reported.</p>}
      <ul className="flex flex-col gap-3">
        {disks?.map((disk) => {
          const used = disk.totalBytes > 0 ? (disk.usedBytes / disk.totalBytes) * 100 : 0;
          const health = healthLabel(disk.health);
          return (
            <li key={disk.id}>
              <div className="flex items-baseline justify-between gap-3 text-[14px]">
                <span className="truncate font-medium">
                  {disk.mount} <span className="text-muted">{disk.fileSystem}</span>
                </span>
                <span className="numeric shrink-0 text-[13px] text-muted">
                  {formatBytes(disk.freeBytes)} free / {formatBytes(disk.totalBytes)}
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
                  style={{ width: `${used}%`, background: used > 90 ? 'var(--bad)' : 'var(--accent)' }}
                />
              </div>
              <p className="mt-1 text-[13px]" style={{ color: health.tone }}>
                {health.text}
              </p>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
