import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '../lib/bridge';
import { onBackendEvent } from '../lib/events';
import { SETTINGS_EVENT, type OverlaySettings } from './types';

/**
 * Overlay settings shared by the HUD, its control panel and the Overlay page.
 * Every change is saved through `overlay_set`, which tells all windows.
 */
export function useOverlaySettings() {
  const [settings, setSettings] = useState<OverlaySettings | null>(null);
  const latest = useRef<OverlaySettings | null>(null);
  latest.current = settings;

  useEffect(() => {
    invoke<OverlaySettings>('overlay_get').then(setSettings).catch(() => {});
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void onBackendEvent<OverlaySettings>(SETTINGS_EVENT, setSettings).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  /** Saves a change; resolves to the shell's reason when it refuses one. */
  const update = useCallback(async (patch: Partial<OverlaySettings>): Promise<string | null> => {
    const current = latest.current;
    if (!current) return null;
    const next = { ...current, ...patch };
    setSettings(next); // instant feedback; the saved copy follows
    try {
      setSettings(await invoke<OverlaySettings>('overlay_set', { settings: next }));
      return null;
    } catch (error) {
      setSettings(current);
      return String(error).replace(/^.*?Error:\s*/, '');
    }
  }, []);

  return { settings, update };
}
