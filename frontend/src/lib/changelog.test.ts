import { describe, expect, it } from 'vitest';
import { formatReleaseDate, parseChangelog, parseReleaseNotes } from './changelog';

const SAMPLE = `# Changelog

Intro text that is not a release.

## [Unreleased]

### Added

- Something in progress.

## [1.2.0] - 2026-12-18

### Added

- Space analyzer with a treemap and
  a Windows-style right-click menu.
- \`Ctrl+K\` search.

### Changed

- Faster scans ([details](https://example.com)).

### Removed

- The old **explorer**.

### Security

- Signed updates.

## [1.0.0] - 2026-12-01

- Initial release.
`;

describe('parseChangelog', () => {
  const releases = parseChangelog(SAMPLE);

  it('reads releases newest first and skips Unreleased', () => {
    expect(releases.map((release) => release.version)).toEqual(['1.2.0', '1.0.0']);
    expect(releases[0]?.date).toBe('2026-12-18');
  });

  it('maps Keep a Changelog headings onto New / Improved / Fixed / Removed', () => {
    const changes = releases[0]!.changes;
    expect(changes.new).toEqual(['Space analyzer with a treemap and a Windows-style right-click menu.', '`Ctrl+K` search.']);
    expect(changes.improved).toEqual(['Faster scans (details).']);
    expect(changes.removed).toEqual(['The old explorer.']);
    expect(changes.fixed).toEqual(['Signed updates.']);
  });

  it('treats bullets without a heading as new', () => {
    expect(releases[1]?.changes.new).toEqual(['Initial release.']);
  });

  it('parses GitHub release notes for the update prompt', () => {
    const release = parseReleaseNotes('2.0.0', '### Fixed\n\n- A crash.\n');
    expect(release?.version).toBe('2.0.0');
    expect(release?.changes.fixed).toEqual(['A crash.']);
    expect(parseReleaseNotes('2.0.0', '')).toBeNull();
  });

  it('formats dates without time-zone drift', () => {
    expect(formatReleaseDate('2026-12-01')).toContain('2026');
    expect(formatReleaseDate('soon')).toBe('soon');
  });
});
