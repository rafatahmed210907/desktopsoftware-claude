import { ScanSearch, Sparkles } from 'lucide-react';
import { useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { notify } from '../../stores/notificationStore';
import type { RepairStep } from '../../types/care';
import type { DiskInfo } from '../../types/metrics';
import { StepList } from '../common/StepList';
import { useJobProgress } from '../drivers/hooks';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { ProgressBar } from '../ui/Display';

/** Checks the file system of a drive and optimizes it. Not in the Store edition: both need administrator rights. */
export function DriveTools({ disk, elevated }: { disk: DiskInfo; elevated: boolean }) {
  const [busy, setBusy] = useState<'check' | 'optimize' | null>(null);
  const [result, setResult] = useState<RepairStep | null>(null);
  const [planned, setPlanned] = useState(false);
  const [asking, setAsking] = useState(false);
  const progress = useJobProgress(['repair']);
  const drive = disk.mount.slice(0, 2);
  const how = disk.kind === 'ssd' ? 'Tells the SSD which blocks are free (TRIM)' : disk.kind === 'hdd' ? 'Puts the parts of files together (defragment)' : 'Windows picks what fits this drive';

  const run = async (kind: 'check' | 'optimize') => {
    setBusy(kind);
    setResult(null);
    setPlanned(false);
    try {
      if (kind === 'check') setResult(await invoke<RepairStep>('drive_check', { drive, ntfs: disk.fileSystem.toUpperCase() === 'NTFS' }));
      else {
        await invoke('drive_optimize', { drive });
        setResult({ label: `Drive ${drive}`, outcome: 'fine', detail: 'It is optimized.' });
      }
    } catch (error) {
      setResult({ label: `Drive ${drive}`, outcome: 'failed', detail: messageOf(error) });
    } finally {
      setBusy(null);
    }
  };
  const later = async () => {
    setAsking(false);
    try {
      await invoke('drive_repair_later', { drive });
      setPlanned(true);
    } catch (error) {
      notify('high', 'Could not plan the repair', messageOf(error));
    }
  };
  // Only a check that found something offers the repair, not an optimization that failed.
  const [checked, setChecked] = useState(false);

  return (
    <div className="flex flex-col gap-2.5 border-t border-border pt-3">
      <div className="flex flex-wrap gap-2">
        <Button size="sm" variant="secondary" icon={ScanSearch} loading={busy === 'check'} disabled={!elevated || busy !== null} onClick={() => { setChecked(true); void run('check'); }}>Check for errors</Button>
        <Button size="sm" variant="secondary" icon={Sparkles} loading={busy === 'optimize'} disabled={!elevated || busy !== null} title={how} onClick={() => { setChecked(false); void run('optimize'); }}>Optimize</Button>
      </div>
      {busy && (
        <div className="flex flex-col gap-1.5">
          <p className="text-[12px] text-muted" role="status">{progress?.message ?? 'Starting…'}{progress?.percent != null && ` · ${Math.round(progress.percent)} %`}</p>
          <ProgressBar value={progress?.percent ?? null} label={`Work on drive ${drive}`} />
        </div>
      )}
      {result && <StepList steps={[result]} />}
      {checked && result?.outcome === 'failed' && !planned && <Button size="sm" variant="primary" onClick={() => setAsking(true)}>Repair at the next restart</Button>}
      {planned && <p className="text-[12px] text-muted" role="status">Windows repairs {drive} at the next restart. That can take a while.</p>}
      <ConfirmDialog
        open={asking}
        title={`Repair ${drive} at the next restart?`}
        body="Windows checks and repairs the drive before it starts. On a large hard disk that can take hours, and it can't be called off any more. Back up important files first."
        confirmLabel="Repair at restart"
        onCancel={() => setAsking(false)}
        onConfirm={() => void later()}
      />
    </div>
  );
}
