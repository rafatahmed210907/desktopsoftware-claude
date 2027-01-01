// Mirrors core_update + the app's updater IPC.

export type UpdateChannel = 'stable' | 'beta' | 'off';
export type UpdatePhase = 'checking' | 'downloading' | 'verifying' | 'ready' | 'idle';
export type InstallKind = 'installed' | 'portable' | 'standalone';

export interface UpdateAsset {
  name: string;
  size: number;
  url: string;
}

export interface UpdateInfo {
  version: string;
  channel: UpdateChannel;
  notes: string;
  publishedAt: string;
  assetName: string;
  assetSize: number;
  assetUrl: string;
  installer?: UpdateAsset | null;
  /** Only what has changed since this version. Utility Updater can use it. */
  small?: UpdateAsset | null;
}

export interface UpdateStatus {
  phase: UpdatePhase;
  detail: string;
  available: UpdateInfo | null;
}

export interface UpdaterInfo {
  currentVersion: string;
  installKind: InstallKind;
  signingConfigured: boolean;
  channel: UpdateChannel;
  staged: 'installer' | 'executable' | null;
  /** Utility Updater ships next to the app and can install the update. */
  updaterAvailable: boolean;
}

export const RELEASES_URL = 'https://github.com/rafatahmed210907/desktopsoftware-claude/releases/latest';

export const INSTALL_KIND_LABEL: Record<InstallKind, string> = {
  installed: 'Installed for this user',
  portable: 'Portable (data stays in its folder)',
  standalone: 'Standalone exe',
};
