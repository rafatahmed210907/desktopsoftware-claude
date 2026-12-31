/**
 * Parses CHANGELOG.md ("Keep a Changelog" format) into release cards.
 * The file is bundled at build time, so every build shows the changelog it
 * was built with, and GitHub release notes (the same markdown) render the
 * same way in the update prompt.
 */

import { locale } from '../lang/say';
export type ChangeKind = 'new' | 'improved' | 'fixed' | 'removed';

export const CHANGE_KINDS: ChangeKind[] = ['new', 'improved', 'fixed', 'removed'];

export const CHANGE_LABEL: Record<ChangeKind, string> = {
  new: 'New',
  improved: 'Improved',
  fixed: 'Fixed',
  removed: 'Removed',
};

export interface Release {
  version: string;
  /** ISO date (yyyy-mm-dd) or '' when unknown. */
  date: string;
  /** What is written above the first list: what the version is about. */
  intro: string;
  changes: Record<ChangeKind, string[]>;
}

const HEADING_KIND: Record<string, ChangeKind> = {
  added: 'new',
  new: 'new',
  changed: 'improved',
  improved: 'improved',
  fixed: 'fixed',
  security: 'fixed',
  removed: 'removed',
  deprecated: 'removed',
};

function emptyChanges(): Record<ChangeKind, string[]> {
  return { new: [], improved: [], fixed: [], removed: [] };
}

/** Markdown links become their text; emphasis markers are dropped. */
function cleanInline(text: string): string {
  return text
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/(\*\*|__)(.+?)\1/g, '$2')
    .replace(/(^|[^*\w])\*([^*\s](?:[^*]*[^*\s])?)\*(?![*\w])/g, '$1$2')
    .replace(/\s+/g, ' ')
    .trim();
}

export function parseChangelog(markdown: string): Release[] {
  const releases: Release[] = [];
  let release: Release | null = null;
  let kind: ChangeKind | null = null;
  let bullet: string | null = null;
  // Before the first list or heading of a version.
  let above = false;

  const flush = () => {
    if (release && kind && bullet !== null) {
      const text = cleanInline(bullet);
      if (text) release.changes[kind].push(text);
    }
    bullet = null;
  };

  for (const raw of markdown.split(/\r?\n/)) {
    const line = raw.trimEnd();
    const version = line.match(/^##\s+\[?([^\]\s]+)\]?(?:\s*-\s*(\d{4}-\d{2}-\d{2}))?/);
    if (version && !line.startsWith('###')) {
      flush();
      const name = version[1] ?? '';
      if (/^unreleased$/i.test(name)) {
        release = null;
        continue;
      }
      release = { version: name.replace(/^v/, ''), date: version[2] ?? '', intro: '', changes: emptyChanges() };
      releases.push(release);
      // Sections without a ### heading count as "new".
      kind = 'new';
      above = true;
      continue;
    }
    const heading = line.match(/^###\s+(.+)$/);
    if (heading) {
      flush();
      above = false;
      kind = HEADING_KIND[(heading[1] ?? '').trim().toLowerCase()] ?? 'improved';
      continue;
    }
    const item = line.match(/^\s*[-*]\s+(.*)$/);
    if (item) {
      flush();
      above = false;
      bullet = item[1] ?? '';
      continue;
    }
    // Indented continuation of the current bullet.
    if (bullet !== null && /^\s+\S/.test(raw)) {
      bullet += ` ${line.trim()}`;
      continue;
    }
    if (release && above && line.trim() !== '') release.intro = cleanInline(`${release.intro} ${line}`);
    if (line.trim() === '') flush();
  }
  flush();
  return releases.filter((entry) => CHANGE_KINDS.some((key) => entry.changes[key].length > 0));
}

/** Parses GitHub release notes (a changelog section without its heading). */
export function parseReleaseNotes(version: string, notes: string): Release | null {
  return parseChangelog(`## [${version}]\n${notes}`)[0] ?? null;
}

/** "December 18, 2026" from "2026-12-18" (no time-zone drift). */
export function formatReleaseDate(date: string): string {
  const match = date.match(/^(\d{4})-(\d{2})-(\d{2})$/);
  if (!match) return date;
  const [, y, m, d] = match;
  return new Date(Number(y), Number(m) - 1, Number(d)).toLocaleDateString(locale(), { year: 'numeric', month: 'short', day: 'numeric' });
}
