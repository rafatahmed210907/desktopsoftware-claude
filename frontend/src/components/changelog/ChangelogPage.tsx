import { ChevronDown } from 'lucide-react';
import { useState } from 'react';
import { CHANGELOG, type ChangeTag } from '../../data/changelog';

const TAG_STYLE: Record<ChangeTag, { label: string; color: string }> = {
  new: { label: 'New', color: 'var(--good)' },
  improved: { label: 'Improved', color: 'var(--cyan, #4fc3d9)' },
  fixed: { label: 'Fixed', color: 'var(--warn)' },
};

function Tag({ tag }: { tag: ChangeTag }) {
  const style = TAG_STYLE[tag];
  return (
    <span
      className="inline-flex w-20 shrink-0 items-center justify-center gap-1 rounded-md border px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-[0.08em]"
      style={{ color: style.color, borderColor: style.color, background: 'rgb(255 255 255 / 0.02)' }}
    >
      {tag === 'new' ? '+' : tag === 'fixed' ? '●' : '✦'} {style.label}
    </span>
  );
}

export function ChangelogPage() {
  const [open, setOpen] = useState<Set<string>>(
    () => new Set(CHANGELOG.filter((release) => release.latest).map((release) => release.version)),
  );

  const toggle = (version: string) => {
    setOpen((current) => {
      const next = new Set(current);
      if (next.has(version)) next.delete(version);
      else next.add(version);
      return next;
    });
  };

  return (
    <div className="flex max-w-4xl flex-col gap-2">
      <p className="mb-4 text-[13px] text-muted">Product updates, newest first.</p>
      <ol className="relative flex flex-col gap-4 border-l border-border pl-6">
        {CHANGELOG.map((release) => {
          const expanded = open.has(release.version);
          return (
            <li key={release.version} className="relative">
              <span
                aria-hidden
                className={`absolute -left-[29px] top-6 h-2 w-2 rounded-full ${
                  release.latest ? 'glow-dot bg-accent' : 'bg-surface-3 outline outline-1 outline-[var(--border-strong)]'
                }`}
              />
              <article
                className={`panel glass overflow-hidden transition-colors ${
                  release.latest ? 'border-[rgb(var(--accent-rgb)/0.28)]' : ''
                }`}
              >
                <button
                  type="button"
                  onClick={() => toggle(release.version)}
                  aria-expanded={expanded}
                  className="flex w-full items-center gap-3 px-4 py-3 text-left"
                >
                  <span className="numeric text-[13px] tracking-[0.14em]">
                    v{release.version.split('').join(' ')}
                  </span>
                  {release.latest && (
                    <span
                      className="rounded-full border px-2 py-0.5 text-[10px] font-semibold uppercase tracking-[0.1em]"
                      style={{ color: 'var(--accent)', borderColor: 'var(--accent)' }}
                    >
                      Latest
                    </span>
                  )}
                  <span className="text-[12px] text-muted">{release.date}</span>
                  <span className="ml-auto flex items-center gap-3 text-[11px] text-faint">
                    {release.changes.length} change{release.changes.length === 1 ? '' : 's'}
                    <ChevronDown
                      size={13}
                      aria-hidden
                      className={`transition-transform duration-150 ${expanded ? '' : '-rotate-90'}`}
                    />
                  </span>
                </button>
                <div
                  className={`grid transition-all duration-200 ${
                    expanded ? 'grid-rows-[1fr] opacity-100' : 'grid-rows-[0fr] opacity-0'
                  }`}
                >
                  <div className="overflow-hidden">
                    <ul className="flex flex-col gap-1.5 border-t border-border/60 px-4 py-3">
                      {release.changes.map((change, index) => (
                        <li
                          key={`${release.version}-${index}`}
                          className="flex items-center gap-3 rounded-md px-1 py-1 transition-colors hover:bg-surface-2"
                        >
                          <Tag tag={change.tag} />
                          <span className="text-[13px] text-muted">{change.text}</span>
                        </li>
                      ))}
                    </ul>
                  </div>
                </div>
              </article>
            </li>
          );
        })}
      </ol>
    </div>
  );
}
