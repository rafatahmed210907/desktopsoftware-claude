export type ChangeTag = 'new' | 'improved' | 'fixed';

export interface ChangeEntry {
  tag: ChangeTag;
  text: string;
}

export interface ChangelogRelease {
  version: string;
  date: string;
  latest?: boolean;
  changes: ChangeEntry[];
}

/** In-app changelog; keep in sync with CHANGELOG.md at each release. */
export const CHANGELOG: ChangelogRelease[] = [
  {
    version: '1.0.1',
    date: 'December 15, 2026',
    latest: true,
    changes: [
      { tag: 'new', text: 'Global search (Ctrl+K) across pages, tweaks, startup apps and disks' },
      { tag: 'new', text: 'Visual effects and power plan controls, read live from Windows' },
      { tag: 'new', text: 'Disk explorer with treemap, progress and Recycle Bin deletes' },
      { tag: 'new', text: 'SMART disk health details and the full Win11Debloat catalog' },
      { tag: 'improved', text: 'Startup manager with Task Manager-style controls' },
      { tag: 'improved', text: 'Faster parallel disk scanning with per-folder caching' },
      { tag: 'improved', text: 'Mythos-inspired design: glass cards, mint accent, glow and starfield' },
      { tag: 'fixed', text: 'Recycle Bin cleaning and batch cleaning of selected targets' },
      { tag: 'fixed', text: 'Sidebar animation, settings switches and debloat layout' },
    ],
  },
  {
    version: '0.1.0',
    date: 'December 1, 2026',
    changes: [
      { tag: 'new', text: 'First build: metrics dashboard, cleaner with quarantine, audit log' },
      { tag: 'new', text: 'Debloat previews with backups and one-click revert' },
    ],
  },
];
