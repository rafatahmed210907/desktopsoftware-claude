import { within } from '../lang/say';
import { useEffect } from 'react';
import { Switch } from '../components/ui/Switch';
import { useWidgetsStore } from '../stores/widgetsStore';

const spoken = (seconds: number) => (seconds < 60 ? `${seconds} seconds` : seconds % 60 ? `${Math.floor(seconds / 60)} min ${seconds % 60} s` : seconds === 60 ? 'a minute' : `${seconds / 60} minutes`);

/** After how many seconds nobody is there: one time for the widgets, the statistics and the keys. */
function useIdleAfter(): number {
  const after = useWidgetsStore((s) => s.pending.desktopIconsAfter ?? s.status?.options?.desktopIconsAfter);
  const refresh = useWidgetsStore((s) => s.refresh);
  const known = after !== undefined;
  useEffect(() => {
    if (!known) void refresh();
  }, [known, refresh]);
  return after ?? 30;
}

/** "Hide when idle", for the keys or the statistics on the screen; with the time in the same place. */
export function IdleSwitch({ what, checked, disabled = false, onChange }: { what: 'keys' | 'statistics'; checked: boolean; disabled?: boolean; onChange: (checked: boolean) => void }) {
  const after = useIdleAfter();
  const apply = useWidgetsStore((s) => s.apply);
  const label = `Hide the ${within(what === 'keys' ? 'Keys' : 'Statistics')} when idle`;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center justify-between gap-3">
        <span className="min-w-0 text-[12.5px] text-muted">
          Hide when idle
          <span className="block text-[11px] text-faint">After {spoken(after)} without a key or the mouse. Back at the first touch. Not while a game or a film fills the screen.</span>
        </span>
        <Switch label={label} checked={checked} disabled={disabled} onChange={() => onChange(!checked)} />
      </div>
      {checked && (
        <label className="flex items-center gap-3 text-[12.5px] text-muted">
          <span className="shrink-0">Idle after</span>
          <input
            type="range" min={5} max={600} step={5} value={after} aria-label="Idle after" aria-valuetext={spoken(after)} disabled={disabled}
            onChange={(event) => apply({ desktopIconsAfter: Number(event.target.value) })} className="h-1.5 min-w-0 flex-1 cursor-pointer accent-[var(--accent)]"
          />
          <span className="tabular w-12 text-right font-semibold text-text">{after} s</span>
        </label>
      )}
    </div>
  );
}
