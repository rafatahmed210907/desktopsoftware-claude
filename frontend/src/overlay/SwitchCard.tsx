import { Switch } from '../components/ui/Switch';

/** The large switch at the top of a tab of the Alt+W panel. */
export function SwitchCard({ on, title, hint, label, onChange }: { on: boolean; title: string; hint: string; label: string; onChange: () => void }) {
  return (
    <div
      className="mx-5 flex items-center justify-between gap-3 rounded-[16px] border px-4 py-3"
      style={{ borderColor: on ? 'rgb(var(--accent-rgb) / 0.6)' : 'var(--border)', background: on ? 'rgb(var(--accent-rgb) / 0.12)' : 'var(--surface-sunken)' }}
    >
      <div>
        <p className="text-[14px] font-semibold text-text">{title}</p>
        <p className="text-[11.5px] text-muted">{hint}</p>
      </div>
      <Switch label={label} checked={on} onChange={onChange} />
    </div>
  );
}
