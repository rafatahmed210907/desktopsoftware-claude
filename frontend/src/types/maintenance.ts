// Mirrors core_model cleaner/startup/audit types.

export type CleanTarget = 'userTemp' | 'windowsTemp' | 'prefetch' | 'recycleBin';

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

export const CLEAN_TARGETS: { id: CleanTarget; label: string; description: string; admin: boolean }[] = [
  { id: 'userTemp', label: 'User temp', description: 'Temporary files in %TEMP% for your account.', admin: false },
  { id: 'windowsTemp', label: 'Windows temp', description: 'C:\\Windows\\Temp leftovers.', admin: true },
  { id: 'prefetch', label: 'Prefetch', description: 'Windows application launch cache.', admin: true },
  { id: 'recycleBin', label: 'Recycle Bin', description: 'Empties the Recycle Bin (not restorable).', admin: false },
];

export type Recommendation = 'safe' | 'review' | 'danger';
export type ChangeKind = 'registry' | 'appx';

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
