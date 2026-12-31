import type { ReactNode } from 'react';
import { Slider } from '../components/ui/Slider';
import { Switch } from '../components/ui/Switch';
import { cn } from '../lib/cn';
import { SIZE_MAX, SIZE_MIN } from './size';
import type { KeyboardSettings } from './types';

const POSITIONS: { label: string; x: number; y: number }[] = [
  { label: 'Top left', x: 2, y: 4 },
  { label: 'Top center', x: 50, y: 4 },
  { label: 'Top right', x: 98, y: 4 },
  { label: 'Bottom left', x: 2, y: 96 },
  { label: 'Bottom center', x: 50, y: 96 },
  { label: 'Bottom right', x: 98, y: 96 },
];

/** A label with its control behind it. */
export function Row({ label, hint, children }: { label: string; hint?: string | undefined; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3">
      <span className="text-[12.5px] text-muted">
        {label}
        {hint && <span className="block text-[11px] text-faint">{hint}</span>}
      </span>
      {children}
    </div>
  );
}

/** The corner or edge buttons of one piece. */
function Spots({ x, y, onPick }: { x: number; y: number; onPick: (x: number, y: number) => void }) {
  return (
    <div className="grid grid-cols-3 gap-1.5">
      {POSITIONS.map((spot) => {
        const active = x === spot.x && y === spot.y;
        return (
          <button
            key={spot.label}
            type="button"
            aria-pressed={active}
            onClick={() => onPick(spot.x, spot.y)}
            className={cn(
              'rounded-full border px-2 py-1 text-[11.5px] font-medium transition-colors',
              active ? 'border-transparent bg-accent text-[var(--on-accent)]' : 'border-[var(--border)] text-muted hover:text-text',
            )}
          >
            {spot.label}
          </button>
        );
      })}
    </div>
  );
}

/** How large the keys and the mouse are and where they stand: on the Keyboard page and in the Alt+W panel. */
export function SizeAndPlace({ settings, update, preview, commit }: {
  settings: KeyboardSettings;
  update: (patch: Partial<KeyboardSettings>) => unknown;
  /** Shows a change at once, without saving it. */
  preview: (patch: Partial<KeyboardSettings>) => void;
  commit: () => void;
}) {
  const set = (patch: Partial<KeyboardSettings>) => void update(patch);
  const apart = settings.separate && settings.mouse;
  const slider = (label: string, key: 'size' | 'mouseSize' | 'x' | 'y' | 'mouseX' | 'mouseY') => {
    const size = key === 'size' || key === 'mouseSize';
    return (
      <Slider
        label={label}
        value={settings[key]}
        min={size ? SIZE_MIN : 0}
        max={size ? SIZE_MAX : 100}
        suffix={size ? '%' : ''}
        onSlide={(value) => preview({ [key]: value })}
        onCommit={commit}
      />
    );
  };
  return (
    <>
      {settings.mouse && (
        <Row label="Same size for both" hint="Keys and mouse">
          <Switch
            label="Same size for both"
            checked={settings.sameSize}
            // The mouse starts from the size it has.
            onChange={() => set(settings.sameSize ? { sameSize: false, mouseSize: settings.size } : { sameSize: true })}
          />
        </Row>
      )}
      {slider(settings.sameSize || !settings.mouse ? 'Size' : 'Key size', 'size')}
      {settings.mouse && !settings.sameSize && slider('Mouse size', 'mouseSize')}
      <hr className="border-[var(--border)]" />
      {apart && <span className="text-[12px] font-semibold text-text">Keys</span>}
      <Spots x={settings.x} y={settings.y} onPick={(x, y) => set({ x, y })} />
      {slider(apart ? 'Keys X' : 'X', 'x')}
      {slider(apart ? 'Keys Y' : 'Y', 'y')}
      {apart && (
        <>
          <hr className="border-[var(--border)]" />
          <span className="text-[12px] font-semibold text-text">Mouse</span>
          <Spots x={settings.mouseX} y={settings.mouseY} onPick={(mouseX, mouseY) => set({ mouseX, mouseY })} />
          {slider('Mouse X', 'mouseX')}
          {slider('Mouse Y', 'mouseY')}
        </>
      )}
    </>
  );
}
