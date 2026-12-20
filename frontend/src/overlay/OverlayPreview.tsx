import { Monitor } from 'lucide-react';
import type { SystemSnapshot } from '../types/metrics';
import { OverlayPlacement, OverlayReadout } from './OverlayReadout';
import type { OverlaySettings } from './types';

/** A small 16:9 "screen" showing exactly where and how the overlay sits. */
export function OverlayPreview({ settings, snapshot }: { settings: OverlaySettings; snapshot: SystemSnapshot | null }) {
  return (
    <div
      className="relative aspect-video w-full overflow-hidden rounded-[14px] border border-[var(--glass-border)]"
      style={{ background: 'linear-gradient(135deg, rgb(var(--accent-rgb) / 0.18), rgb(0 0 0 / 0.55) 45%, rgb(0 0 0 / 0.75))' }}
      aria-label="Overlay preview"
      role="img"
    >
      <Monitor size={56} strokeWidth={1} className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 text-[var(--hud-white)] opacity-10" aria-hidden />
      <div className="absolute inset-[4%]">
        <OverlayPlacement settings={settings}>
          <OverlayReadout settings={settings} snapshot={snapshot} scale={0.62} />
        </OverlayPlacement>
      </div>
    </div>
  );
}
