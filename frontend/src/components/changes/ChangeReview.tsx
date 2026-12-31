import { told, valueSaid } from '../../lang/say';
import { Check, ChevronDown, ChevronUp, GitCompareArrows, X } from 'lucide-react';
import { useMemo, useState } from 'react';
import { useChanges, type ChangeKind } from '../../stores/changesStore';
import { Button, IconButton } from '../ui/Button';
import { Badge } from '../ui/Display';
import type { Tone } from '../ui/tone';

const KIND: Record<ChangeKind, { label: string; tone: Tone }> = {
  modified: { label: 'Changed', tone: 'accent' },
  added: { label: 'Added', tone: 'good' },
  deleted: { label: 'Removed', tone: 'bad' },
};

const countOf = (count: number) => `${count} change${count === 1 ? '' : 's'}`;

/**
 * Floating review panel for staged changes (the look of the app and anything
 * else that stages instead of applying immediately): save or discard one
 * change, a section, or everything.
 */
export function ChangeReview() {
  const changes = useChanges((s) => s.changes);
  const open = useChanges((s) => s.reviewOpen);
  const setOpen = useChanges((s) => s.setReviewOpen);
  const save = useChanges((s) => s.save);
  const discard = useChanges((s) => s.discard);
  const saveSection = useChanges((s) => s.saveSection);
  const discardSection = useChanges((s) => s.discardSection);
  const saveAll = useChanges((s) => s.saveAll);
  const discardAll = useChanges((s) => s.discardAll);
  const [collapsedSections, setCollapsedSections] = useState<Set<string>>(new Set());

  const sections = useMemo(() => {
    const map = new Map<string, typeof changes>();
    for (const change of changes) {
      const list = map.get(change.section) ?? [];
      list.push(change);
      map.set(change.section, list);
    }
    return [...map.entries()];
  }, [changes]);

  if (changes.length === 0) return null;

  if (!open) {
    return (
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="glass-raised fixed bottom-4 right-4 z-[65] flex items-center gap-2 px-3 py-2 text-[12px] text-text"
        aria-label={`Review ${countOf(changes.length)} not saved yet`}
      >
        <GitCompareArrows size={13} className="text-accent" aria-hidden />
        {countOf(changes.length)} not saved
      </button>
    );
  }

  const toggleSection = (section: string) => {
    setCollapsedSections((current) => {
      const next = new Set(current);
      if (next.has(section)) next.delete(section);
      else next.add(section);
      return next;
    });
  };

  return (
    <aside aria-label="Changes not saved yet" className="glass-raised animate-rise-in fixed bottom-4 right-4 z-[65] flex max-h-[70vh] w-96 flex-col overflow-hidden">
      <header className="flex items-center gap-2.5 border-b border-border px-4 py-2.5">
        <span className="grid h-7 w-7 place-items-center rounded-[10px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.12)' }}>
          <GitCompareArrows size={14} aria-hidden />
        </span>
        <p className="flex-1 text-[13px] font-semibold text-text">Review your changes</p>
        <Badge tone="warn">{countOf(changes.length)} not saved</Badge>
        <IconButton icon={ChevronDown} label="Fold the change review" size={14} className="h-7 w-7" onClick={() => setOpen(false)} />
      </header>

      <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-3">
        {sections.map(([section, items]) => {
          const collapsed = collapsedSections.has(section);
          return (
            <section key={section} className="rounded-[var(--r-sm)] border border-border" style={{ background: 'var(--surface-sunken)' }} aria-label={section}>
              <header className="flex items-center gap-2 px-3 py-2">
                <p className="min-w-0 flex-1 truncate text-[12.5px] font-semibold text-text">{section}</p>
                <span className="text-[11px] text-muted">{countOf(items.length)}</span>
                <IconButton
                  icon={collapsed ? ChevronDown : ChevronUp}
                  label={collapsed ? `Expand ${section}` : `Collapse ${section}`}
                  size={13}
                  className="h-6 w-6"
                  aria-expanded={!collapsed}
                  onClick={() => toggleSection(section)}
                />
              </header>

              {!collapsed && (
                <div className="flex flex-col gap-1 border-t border-border px-3 py-2">
                  {items.map((change) => {
                    const kind = KIND[change.kind];
                    const detail =
                      change.before !== undefined && change.after !== undefined
                        ? `${valueSaid(change.before)} → ${valueSaid(change.after)}`
                        : valueSaid(change.after ?? change.before ?? '');
                    return (
                      <div key={change.id} className="flex items-center gap-2 py-1">
                        <div className="min-w-0 flex-1">
                          <p className="flex items-center gap-1.5 text-[12px] text-text">
                            <span className="truncate">{told(change.label)}</span>
                            <Badge tone={kind.tone}>{kind.label}</Badge>
                          </p>
                          {detail && <p className="truncate text-[11px] text-muted">{detail}</p>}
                        </div>
                        <IconButton icon={Check} label={`Save ${told(change.label)}`} size={14} className="h-7 w-7 text-good" onClick={() => void save(change.id)} />
                        <IconButton icon={X} label={`Discard ${told(change.label)}`} size={14} className="h-7 w-7 text-bad" onClick={() => discard(change.id)} />
                      </div>
                    );
                  })}
                  {/* With one section, "Save all" below already does this. */}
                  {sections.length > 1 && (
                    <div className="mt-1 flex items-center justify-between">
                      <Button size="sm" variant="secondary" icon={Check} onClick={() => void saveSection(section)}>
                        Save section
                      </Button>
                      <Button size="sm" variant="ghost" onClick={() => discardSection(section)}>
                        Discard section
                      </Button>
                    </div>
                  )}
                </div>
              )}
            </section>
          );
        })}
      </div>

      <footer className="flex items-center justify-end gap-2 border-t border-border px-3 py-2.5">
        <Button size="sm" variant="ghost" onClick={discardAll}>
          Discard all
        </Button>
        <Button size="sm" variant="primary" icon={Check} onClick={() => void saveAll()}>
          Save all
        </Button>
      </footer>
    </aside>
  );
}
