import changelogMarkdown from '../../../CHANGELOG.md?raw';
import { parseChangelog } from '../lib/changelog';
import type { Release } from '../lib/changelog';

/**
 * Release history parsed from the repository's CHANGELOG.md, bundled at
 * build time: each build ships exactly the changelog it was built with.
 */
export const CHANGELOG: Release[] = parseChangelog(changelogMarkdown);
