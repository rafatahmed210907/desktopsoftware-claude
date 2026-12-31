import { CheckCircle2, Wrench, XCircle } from 'lucide-react';
import type { Outcome, RepairStep } from '../../types/care';

const ICON: Record<Outcome, { icon: typeof Wrench; tone: string }> = {
  fine: { icon: CheckCircle2, tone: 'text-good' },
  repaired: { icon: Wrench, tone: 'text-accent' },
  failed: { icon: XCircle, tone: 'text-bad' },
};

/** What was looked at, and how it went. */
export function StepList({ steps }: { steps: RepairStep[] }) {
  return (
    <ul className="flex flex-col gap-2" role="status">
      {steps.map(({ label, outcome, detail }) => {
        const { icon: Icon, tone } = ICON[outcome];
        return (
          <li key={label} className="flex gap-2.5 rounded-[var(--r-sm)] p-2.5" style={{ background: 'var(--surface-sunken)' }}>
            <Icon size={16} className={`mt-0.5 shrink-0 ${tone}`} aria-hidden />
            <div className="min-w-0">
              <p className="text-[12.5px] font-medium text-text">{label}</p>
              <p className="break-words text-[12px] text-muted">{detail}</p>
            </div>
          </li>
        );
      })}
    </ul>
  );
}
