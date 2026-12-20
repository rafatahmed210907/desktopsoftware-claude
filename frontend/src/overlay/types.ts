export type OverlayLayout = 'stacked' | 'linear' | 'double';
export type OverlayFontSize = 'small' | 'standard' | 'large';
export type OverlayFontColor = 'white' | 'accent' | 'green' | 'cyan' | 'yellow';

/** Mirrors `OverlaySettings` in crates/app/src/overlay.rs. */
export interface OverlaySettings {
  enabled: boolean;
  metrics: string[];
  layout: OverlayLayout;
  /** Position as a percentage of the screen, 0 = left / top. */
  x: number;
  y: number;
  /** Background opacity, 0-100. */
  opacity: number;
  fontSize: OverlayFontSize;
  fontColor: OverlayFontColor;
  hotkey: string;
}

export const SETTINGS_EVENT = 'overlay://settings';
