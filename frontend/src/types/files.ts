// Mirrors crates/core-files.

export interface ScanEntry {
  name: string;
  path: string;
  isDir: boolean;
  sizeBytes: number;
  files: number;
  folders: number;
  modifiedMs: number | null;
}

export interface ScanResult {
  root: string;
  entries: ScanEntry[];
  totalSize: number;
  totalFiles: number;
  totalFolders: number;
  skipped: number;
  elapsedMs: number;
}

export interface ScanProgress {
  path: string;
  files: number;
  folders: number;
  bytes: number;
}

export type FileCategory =
  | 'video' | 'images' | 'audio' | 'documents' | 'archives'
  | 'code' | 'programs' | 'diskImages' | 'system' | 'other';

export interface CategoryTotal {
  category: FileCategory;
  bytes: number;
  files: number;
}

export interface LargeFile {
  path: string;
  name: string;
  sizeBytes: number;
  modifiedMs: number | null;
  category: FileCategory;
}

export interface Analysis {
  root: string;
  totalBytes: number;
  totalFiles: number;
  totalFolders: number;
  categories: CategoryTotal[];
  largest: LargeFile[];
  skipped: number;
  elapsedMs: number;
}

export interface DuplicateFile {
  path: string;
  modifiedMs: number | null;
}

export interface DuplicateGroup {
  hash: string;
  sizeBytes: number;
  files: DuplicateFile[];
  wastedBytes: number;
}

export interface DuplicateReport {
  root: string;
  groups: DuplicateGroup[];
  filesScanned: number;
  bytesHashed: number;
  wastedBytes: number;
  elapsedMs: number;
}

export interface DuplicateProgress {
  stage: 'listing' | 'comparing';
  files: number;
  done: number;
  total: number;
}

export interface KnownFolder {
  id: string;
  label: string;
  path: string;
}

export const SCAN_PROGRESS_EVENT = 'scan://progress';
export const DUPLICATES_PROGRESS_EVENT = 'duplicates://progress';

export const CATEGORY_LABEL: Record<FileCategory, string> = {
  video: 'Video',
  images: 'Images',
  audio: 'Audio',
  documents: 'Documents',
  archives: 'Archives',
  code: 'Code & dev',
  programs: 'Programs',
  diskImages: 'Disk images',
  system: 'Logs & temp',
  other: 'Other',
};

/** Category colors are token-based so they follow light/dark mode. */
export const CATEGORY_COLOR: Record<FileCategory, string> = {
  video: 'var(--cat-video)',
  images: 'var(--cat-images)',
  audio: 'var(--cat-audio)',
  documents: 'var(--cat-documents)',
  archives: 'var(--cat-archives)',
  code: 'var(--cat-code)',
  programs: 'var(--cat-programs)',
  diskImages: 'var(--cat-disk)',
  system: 'var(--cat-system)',
  other: 'var(--cat-other)',
};
