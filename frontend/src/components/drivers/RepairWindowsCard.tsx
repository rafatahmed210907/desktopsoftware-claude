import { ShieldCheck } from 'lucide-react';
import { useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import type { RepairStep } from '../../types/care';
import { StepList } from '../common/StepList';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { ProgressBar } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { useJobProgress } from './hooks';

const TITLES = { fine: 'Nothing was wrong', repaired: 'Windows is repaired', failed: 'Not everything could be repaired' };

/** DISM and then SFC, as one step with one plain result. */
export function RepairWindowsCard({ disabled }: { disabled: boolean }) {
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [steps, setSteps] = useState<RepairStep[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const progress = useJobProgress(['repair']);

  const run = async () => {
    setAsking(false);
    setBusy(true);
    setSteps(null);
    setError(null);
    try {
      setSteps(await invoke<RepairStep[]>('repair_system'));
    } catch (failure) {
      setError(messageOf(failure));
    } finally {
      setBusy(false);
    }
  };
  const worst = steps?.some(({ outcome }) => outcome === 'failed') ? 'failed' : steps?.some(({ outcome }) => outcome === 'repaired') ? 'repaired' : 'fine';

  return (
    <GlassCard
      title="Repair system files"
      subtitle="Windows checks its own files and replaces damaged ones. For crashes, errors at updates, or parts of Windows that no longer open."
      actions={<Button variant="primary" icon={ShieldCheck} loading={busy} disabled={disabled || busy} onClick={() => setAsking(true)}>{busy ? 'Working…' : 'Check and repair'}</Button>}
    >
      {busy && (
        <div className="flex flex-col gap-2">
          <p className="text-[12.5px] text-muted" role="status">{progress?.message ?? 'Starting…'}{progress?.percent != null && ` · ${Math.round(progress.percent)} %`}</p>
          <ProgressBar value={progress?.percent ?? null} label="Repair of Windows" />
          <p className="text-[12px] text-faint">You can go on working. It often stays at one number for minutes.</p>
        </div>
      )}
      {error && <p className="callout callout-bad text-[12.5px]" role="alert">{error}</p>}
      {steps && (
        <div className="flex flex-col gap-2.5">
          <p className="text-[14px] font-semibold text-text">{TITLES[worst]}</p>
          <StepList steps={steps} />
          {worst === 'repaired' && <p className="text-[12px] text-muted">Restart Windows, so that it uses the new files.</p>}
        </div>
      )}
      <ConfirmDialog
        open={asking}
        title="Check and repair Windows?"
        body="This takes 10 to 30 minutes. Your own files are not touched. If something is damaged, Windows gets the right files from Windows Update, so stay connected."
        confirmLabel="Start"
        onCancel={() => setAsking(false)}
        onConfirm={() => void run()}
      />
    </GlassCard>
  );
}
