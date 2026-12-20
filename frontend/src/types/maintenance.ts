// Mirrors core_model cleaner/startup/audit types.

export type CleanTarget =
  | 'userTemp' | 'windowsTemp' | 'prefetch' | 'recycleBin' | 'thumbnailCache'
  | 'chromeCache' | 'edgeCache' | 'braveCache' | 'operaCache' | 'firefoxCache'
  | 'shaderCache' | 'crashDumps' | 'windowsUpdateCache' | 'deliveryOptimization'
  | 'windowsLogs' | 'appCaches' | 'devCaches';

export type SkipReason = 'tooRecent' | 'reparsePoint' | 'outsideAllowlist' | 'locked' | 'directory';

export interface PlannedFile {
  path: string;
  sizeBytes: number;
  modifiedMs: number;
}

export interface SkippedFile {
  path: string;
  reason: SkipReason;
}

export interface CleanPlan {
  planId: string;
  target: CleanTarget;
  files: PlannedFile[];
  skipped: SkippedFile[];
  totalBytes: number;
  createdAtMs: number;
  /** Running apps that lock files here (close them for a full clean). */
  runningApps?: string[];
}

export type CleanStatus =
  | { status: 'quarantined' }
  | { status: 'emptied' }
  | { status: 'failed'; error: string };

export interface CleanReceipt {
  path: string;
  sizeBytes: number;
  status: CleanStatus;
  restoreId: string | null;
}

export interface CleanReport {
  planId: string;
  target: CleanTarget;
  freedBytes: number;
  receipts: CleanReceipt[];
  finishedAtMs: number;
}

export interface QuarantineEntry {
  id: string;
  originalPath: string;
  sizeBytes: number;
  quarantinedAtMs: number;
  expiresAtMs: number;
  sha256: string;
}

export type StartupLocation = 'currentUserRun' | 'machineRun' | 'userStartupFolder';

export interface StartupEntry {
  id: string;
  name: string;
  command: string;
  location: StartupLocation;
  enabled: boolean;
  requiresAdmin: boolean;
}

export type Privilege = 'standard' | 'elevated';
export type AuditOutcome = 'success' | 'failure' | 'cancelled' | 'denied';

export interface AuditEntry {
  id: string;
  atMs: number;
  operation: string;
  phase: string;
  actor: string;
  privilege: Privilege;
  outcome: AuditOutcome;
  targetHash: string;
  risk: string;
  detail: string;
  session: string;
  version: string;
}

export type CleanGroup = 'system' | 'browsers' | 'graphics' | 'windows' | 'apps';

export interface CleanTargetInfo {
  id: CleanTarget;
  label: string;
  description: string;
  admin: boolean;
  group: CleanGroup;
}

export const CLEAN_GROUPS: { id: CleanGroup; label: string; description: string }[] = [
  { id: 'system', label: 'System junk', description: 'Temporary files, thumbnails and the Recycle Bin.' },
  { id: 'browsers', label: 'Browsers', description: 'Web caches only. Never history, cookies or saved passwords.' },
  { id: 'graphics', label: 'Graphics & crashes', description: 'Shader caches rebuild automatically; crash dumps are leftovers.' },
  { id: 'windows', label: 'Windows Update & logs', description: 'Downloaded updates already installed, servicing logs.' },
  { id: 'apps', label: 'Apps & developer', description: 'Discord, VS Code, Slack, Teams, Spotify, npm, pip, NuGet.' },
];

export const CLEAN_TARGETS: CleanTargetInfo[] = [
  { id: 'userTemp', group: 'system', label: 'User temp', description: 'Temporary files in %TEMP% for your account.', admin: false },
  { id: 'windowsTemp', group: 'system', label: 'Windows temp', description: 'C:\\Windows\\Temp leftovers.', admin: true },
  { id: 'prefetch', group: 'system', label: 'Prefetch', description: 'Windows app launch cache. Rebuilt as you use apps.', admin: true },
  { id: 'thumbnailCache', group: 'system', label: 'Thumbnail cache', description: 'Explorer thumbnails and icon cache. Rebuilt on demand.', admin: false },
  { id: 'recycleBin', group: 'system', label: 'Recycle Bin', description: 'Empties the Recycle Bin. This one is not restorable.', admin: false },
  { id: 'chromeCache', group: 'browsers', label: 'Google Chrome', description: 'HTTP, code and GPU caches for every profile.', admin: false },
  { id: 'edgeCache', group: 'browsers', label: 'Microsoft Edge', description: 'HTTP, code and GPU caches for every profile.', admin: false },
  { id: 'braveCache', group: 'browsers', label: 'Brave', description: 'HTTP, code and GPU caches for every profile.', admin: false },
  { id: 'firefoxCache', group: 'browsers', label: 'Firefox', description: 'cache2 for every profile.', admin: false },
  { id: 'operaCache', group: 'browsers', label: 'Opera / Opera GX', description: 'Browser cache.', admin: false },
  { id: 'shaderCache', group: 'graphics', label: 'GPU shader caches', description: 'DirectX, NVIDIA, AMD and Intel shader caches.', admin: false },
  { id: 'crashDumps', group: 'graphics', label: 'Crash dumps & error reports', description: 'App crash dumps and Windows Error Reporting files.', admin: false },
  { id: 'windowsUpdateCache', group: 'windows', label: 'Windows Update downloads', description: 'Update packages Windows already installed.', admin: true },
  { id: 'deliveryOptimization', group: 'windows', label: 'Delivery Optimization', description: 'Update pieces cached for sharing with other PCs.', admin: true },
  { id: 'windowsLogs', group: 'windows', label: 'Setup & servicing logs', description: 'Old CBS, DISM and Windows Update logs.', admin: true },
  { id: 'appCaches', group: 'apps', label: 'App caches', description: 'Discord, VS Code, Slack, Teams and Spotify caches.', admin: false },
  { id: 'devCaches', group: 'apps', label: 'Developer caches', description: 'npm, pip, NuGet and Yarn package caches. Re-downloaded when needed.', admin: false },
];

export type Recommendation = 'safe' | 'review' | 'danger';
export type ChangeKind = 'registry' | 'appx' | 'scheduledTask';

export interface DebloatPreset {
  id: string;
  label: string;
  description: string;
  itemIds: string[];
}

export interface DebloatItem {
  id: string;
  category: string;
  name: string;
  description: string;
  recommendation: Recommendation;
  privilege: Privilege;
  kind: ChangeKind;
  target: string;
  windows11Only: boolean;
  /** Items sharing a choice group are alternatives: pick at most one. */
  choice?: string;
}

export interface RegistryChange {
  itemId: string;
  key: string;
  valueName: string;
  value: string;
}

export interface DebloatPlan {
  planId: string;
  items: DebloatItem[];
  changes: RegistryChange[];
  createdAtMs: number;
}

export interface DebloatReceipt {
  itemId: string;
  applied: boolean;
  detail: string;
}

export interface DebloatReport {
  planId: string;
  receipts: DebloatReceipt[];
  appliedCount: number;
  failedCount: number;
}

export type UpdateChannel = 'stable' | 'beta' | 'off';
export type UpdatePhase = 'checking' | 'downloading' | 'verifying' | 'ready' | 'idle';

export interface UpdateInfo {
  version: string;
  channel: UpdateChannel;
  notes: string;
  publishedAt: string;
  assetName: string;
  assetSize: number;
  assetUrl: string;
}

export interface UpdateStatus {
  phase: UpdatePhase;
  detail: string;
  available: UpdateInfo | null;
}
