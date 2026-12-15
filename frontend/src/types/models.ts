export type ThemeName = 'midnight' | 'cyan' | 'violet' | 'ember' | 'lime' | 'amber';

export interface AppSettings {
  theme: ThemeName;
  reduceMotion: boolean;
  glassBlur: boolean;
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
}

export type ViewId =
  | 'dashboard'
  | 'disks'
  | 'network'
  | 'cleaner'
  | 'startup'
  | 'debloat'
  | 'updater'
  | 'audit'
  | 'effects'
  | 'power'
  | 'changelog'
  | 'settings';
