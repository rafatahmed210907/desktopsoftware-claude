import { useKeyboardSettings } from '../../keyboard/useKeyboardSettings';
import { useOverlaySettings } from '../../overlay/useOverlaySettings';
import { Switch } from '../ui/Switch';

function Line({ label, name, hint, on, onChange }: { label: string; name: string; hint: string; on: boolean; onChange: () => void }) {
  return (
    <div className="flex items-center justify-between gap-4">
      <span className="min-w-0 text-[12.5px] text-text">
        {name}
        <span className="block text-[11.5px] leading-snug text-muted">{hint}</span>
      </span>
      <Switch label={label} checked={on} onChange={onChange} />
    </div>
  );
}

/** The keys and the statistics on the screen are not part of the widgets, but fade out with them. */
export function IdleOverlays() {
  const keyboard = useKeyboardSettings();
  const overlay = useOverlaySettings();
  const { settings: keys } = keyboard;
  const { settings: statistics } = overlay;
  if (!keys || !statistics) return null;
  const state = (enabled: boolean, page: string) => (enabled ? 'Back at the first touch. They stay while a game or a film fills the screen.' : `Not on the screen now. You switch them on under ${page}.`);
  return (
    <div className="grid grid-cols-1 gap-x-12 gap-y-3 xl:grid-cols-2">
      <Line label="Hide the keys when idle" name="Hide the keyboard overlay" hint={state(keys.enabled, 'Keyboard')} on={keys.hideIdle} onChange={() => void keyboard.update({ hideIdle: !keys.hideIdle })} />
      <Line label="Hide the statistics when idle" name="Hide the performance overlay" hint={state(statistics.enabled, 'Overlay')} on={statistics.hideIdle} onChange={() => void overlay.update({ hideIdle: !statistics.hideIdle })} />
    </div>
  );
}
