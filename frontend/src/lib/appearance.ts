import { MotionGlobalConfig } from 'motion/react';
import { useEffect, useSyncExternalStore } from 'react';
import type { AppSettings } from '../types/models';
import { bridgeAvailable, invoke } from './bridge';

const DARK_QUERY = '(prefers-color-scheme: dark)';

function subscribeSystemDark(onChange: () => void) {
  const query = window.matchMedia(DARK_QUERY);
  query.addEventListener('change', onChange);
  return () => query.removeEventListener('change', onChange);
}

/** Live Windows app-mode preference (light/dark). */
export function useSystemDark(): boolean {
  return useSyncExternalStore(
    subscribeSystemDark,
    () => window.matchMedia(DARK_QUERY).matches,
    () => false,
  );
}

/** "system" resolved against the OS right now. */
export function resolveMode(mode: AppSettings['mode'], systemDark: boolean): 'light' | 'dark' {
  if (mode === 'system') return systemDark ? 'dark' : 'light';
  return mode;
}

/**
 * Mirrors appearance settings onto <html> data attributes (the CSS tokens
 * key off them) and asks the shell for the native backdrop. When the shell
 * reports none (old Windows, browser preview, user choice) the page paints
 * its own gradient mesh via data-backdrop="mesh".
 */
export function useAppearance(settings: AppSettings | null): 'light' | 'dark' {
  const systemDark = useSystemDark();
  const resolved = resolveMode(settings?.mode ?? 'light', systemDark);

  useEffect(() => {
    if (!settings) return;
    const root = document.documentElement;
    root.dataset.mode = resolved;
    root.dataset.theme = settings.theme;
    root.dataset.glass = settings.glassIntensity;
    root.dataset.motion = settings.motionLevel;
    // "Off" means no movement at all, including fades MotionConfig keeps.
    MotionGlobalConfig.skipAnimations = settings.motionLevel === 'off';
  }, [settings, resolved]);

  const backdrop = settings?.backdrop;
  const mode = settings?.mode;
  useEffect(() => {
    if (!backdrop || !mode) return;
    const root = document.documentElement;
    if (!bridgeAvailable) {
      root.dataset.backdrop = 'mesh';
      return;
    }
    let cancelled = false;
    invoke<'mica' | 'acrylic' | 'none'>('window_apply_backdrop', { resolvedMode: resolved })
      .then((applied) => {
        if (!cancelled) root.dataset.backdrop = applied === 'none' ? 'mesh' : 'native';
      })
      .catch(() => {
        if (!cancelled) root.dataset.backdrop = 'mesh';
      });
    return () => {
      cancelled = true;
    };
  }, [backdrop, mode, resolved]);

  return resolved;
}
