import { parseReleaseNotes } from '../../lib/changelog';
import type { UpdateInfo } from '../../types/update';
import { ReleaseSections } from '../changelog/ChangelogPage';

/** Release notes from the GitHub release body (CHANGELOG.md section). */
export function UpdateNotes({ info }: { info: UpdateInfo }) {
  const release = parseReleaseNotes(info.version, info.notes ?? '');
  if (!release) return <p className="text-[12.5px] text-muted">{info.notes || 'No release notes were published for this version.'}</p>;
  return <ReleaseSections release={release} />;
}
