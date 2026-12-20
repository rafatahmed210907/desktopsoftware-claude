import { OverlayPlacement, OverlayReadout } from './OverlayReadout';
import { useLiveSnapshot } from './useLiveSnapshot';
import { useOverlaySettings } from './useOverlaySettings';

/**
 * The HUD window: a transparent, click-through layer over the whole primary
 * monitor (the shell sets that up). It only draws the readout.
 */
export function OverlayHud() {
  const { settings } = useOverlaySettings();
  const snapshot = useLiveSnapshot();
  if (!settings) return null;
  return (
    <div className="fixed inset-0 overflow-hidden">
      <OverlayPlacement settings={settings}>
        <OverlayReadout settings={settings} snapshot={snapshot} />
      </OverlayPlacement>
    </div>
  );
}
