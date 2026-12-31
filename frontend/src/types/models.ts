export type ThemeName = 'midnight' | 'blue' | 'violet' | 'cyan' | 'ember' | 'lime' | 'amber';
export type ColorMode = 'light' | 'dark' | 'system';
export type GlassIntensity = 'off' | 'subtle' | 'normal' | 'vivid';
export type MotionLevel = 'full' | 'reduced' | 'off';
export type BackdropKind = 'mica' | 'acrylic' | 'glass' | 'none';

export interface AppSettings {
  /** Code of the language; empty until somebody new has chosen one. */
  language: string;
  theme: ThemeName;
  mode: ColorMode;
  glassIntensity: GlassIntensity;
  motionLevel: MotionLevel;
  backdrop: BackdropKind;
  desktopNotifications: boolean;
  closeToTray: boolean;
  updateChannel: 'stable' | 'beta' | 'off';
  autoCheckUpdates: boolean;
  skippedVersion: string;
  autoHideSidebar: boolean;
  sidebarCollapsed: boolean;
  metricsIntervalMs: 1000 | 2000 | 5000;
  networkUnit: 'bits' | 'bytes';
  startMinimized: boolean;
  startWithWindows: boolean;
  alwaysStartAsAdmin: boolean;
  logLevel: 'error' | 'warn' | 'info' | 'debug';
}

export interface ReadyInfo {
  version: string;
  platform: string;
  /** Mica is part of Windows 11. */
  micaAvailable?: boolean;
}

export type ViewId =
  | 'dashboard'
  | 'performance'
  | 'overlay'
  | 'keyboard'
  | 'processes'
  | 'services'
  | 'disks'
  | 'analyzer'
  | 'largefiles'
  | 'cleaner'
  | 'quarantine'
  | 'debloat'
  | 'startup'
  | 'power'
  | 'effects'
  | 'displayColor'
  | 'notifications'
  | 'audit'
  | 'updater'
  | 'changelog'
  | 'driverScan'
  | 'programs'
  | 'driverComponents'
  | 'driverBackup'
  | 'driverTools'
  | 'driverHistory'
  | 'widgets'
  | 'widgetLook'
  | 'widgetBar'
  | 'widgetPanels'
  | 'widgetKeys'
  | 'widgetWindows'
  | 'widgetAlerts'
  | 'widgetAccounts'
  | 'widgetDesktop'
  | 'widgetNotch'
  | 'widgetInside'
  | 'settings';
