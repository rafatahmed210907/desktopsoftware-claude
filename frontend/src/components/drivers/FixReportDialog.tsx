import { CheckCircle2, RotateCcw, XCircle } from 'lucide-react';
import type { FixReport } from '../../types/drivers';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';

/** Step-by-step result of a fix tool. */
export function FixReportDialog({ report, onClose }: { report: FixReport | null; onClose: () => void }) {
  return (
    <Dialog
      open={report !== null}
      onClose={onClose}
      title={report?.title ?? ''}
      description={report?.steps.every((step) => step.ok) ? 'Every step finished.' : 'Some steps did not finish. Details below.'}
      footer={<Button variant="primary" onClick={onClose}>Done</Button>}
    >
      {report && (
        <ul className="flex flex-col gap-2">
          {report.steps.map((step, index) => (
            <li key={`${step.label}-${index}`} className="flex gap-2.5 rounded-[var(--r-sm)] p-2.5" style={{ background: 'var(--surface-sunken)' }}>
              {step.ok ? <CheckCircle2 size={16} className="mt-0.5 shrink-0 text-good" aria-hidden /> : <XCircle size={16} className="mt-0.5 shrink-0 text-bad" aria-hidden />}
              <div className="min-w-0">
                <p className="text-[12.5px] font-medium text-text">{step.label}</p>
                <p className="break-words text-[12px] text-muted">{step.detail}</p>
              </div>
            </li>
          ))}
          {report.restartRecommended && (
            <li className="flex items-center gap-2 text-[12px] text-muted">
              <RotateCcw size={14} aria-hidden /> Restart the PC to finish the network reset.
            </li>
          )}
        </ul>
      )}
    </Dialog>
  );
}
