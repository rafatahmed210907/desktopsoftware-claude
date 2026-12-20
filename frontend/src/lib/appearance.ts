import { MotionGlobalConfig } from 'motion/react';
import { useEffect, useMemo, useSyncExternalStore } from 'react';
import { useChanges } from '../stores/changesStore';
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

/** Change-review labels of the appearance settings, mapped to their keys. */
export const APPEARANCE_LABELS = {
  'Color mode': 'mode',
  'Accent theme': 'theme',
  'Glass intensity': 'glassIntensity',
  Motion: 'motionLevel',
  'Window backdrop': 'backdrop',
} as const satisfies Record<string, keyof AppSettings>;

/**
 * Saved settings with any unsaved appearance changes laid on top, so a
 * choice in Settings shows at once. Discarding the change (or leaving
 * Settings without saving) drops it and the saved look comes back.
 */
export function usePreviewSettings(settings: AppSettings | null): AppSettings | null {
  const changes = useChanges((s) => s.changes);
  return useMemo(() => {
    if (!settings) return settings;
    const preview: Record<string, unknown> = { ...settings };
    for (const change of changes) {
      const key = change.section === 'Settings' ? APPEARANCE_LABELS[change.label as keyof typeof APPEARANCE_LABELS] : undefined;
      if (key && change.after !== undefined) preview[key] = change.after;
    }
    return preview as unknown as AppSettings;
  }, [settings, changes]);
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
    // Without a native material the page paints its gradient mesh.
    const painted = 'mesh';
    if (!bridgeAvailable) {
      root.dataset.backdrop = painted;
      return;
    }
    let cancelled = false;
    // backdrop/mode may be unsaved previews; the shell applies them as given.
    invoke<'mica' | 'acrylic' | 'glass' | 'none'>('window_apply_backdrop', { resolvedMode: resolved, backdrop, mode })
      .then((applied) => {
        if (cancelled) return;
        // Mica is drawn by Windows; Acrylic and Glass are the painted wallpaper.
        root.dataset.backdrop = applied === 'none' ? 'mesh' : applied === 'mica' ? 'native' : 'wallpaper';
        // Which material, so the page tint can suit it (see tokens.css).
        root.dataset.material = applied;
      })
      .catch(() => {
        if (!cancelled) root.dataset.backdrop = painted;
      });
    return () => {
      cancelled = true;
    };
  }, [backdrop, mode, resolved]);

  return resolved;
}
