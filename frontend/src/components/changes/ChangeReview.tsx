import { Check, ChevronDown, ChevronUp, GitCompareArrows, Trash2, X } from 'lucide-react';
import { useMemo, useState } from 'react';
import { useChanges, type ChangeKind } from '../../stores/changesStore';

const KIND_STYLE: Record<ChangeKind, { label: string; color: string; background: string }> = {
  modified: { label: 'modified', color: '#60a5fa', background: 'rgb(96 165 250 / 0.14)' },
  added: { label: 'added', color: 'var(--good)', background: 'rgb(74 222 128 / 0.14)' },
  deleted: { label: 'deleted', color: 'var(--bad)', background: 'rgb(251 113 133 / 0.14)' },
};

/**
 * Floating review panel for staged changes (settings toggles and anything else
 * that stages instead of applying immediately): per-change accept/discard,
 * per-section save, and save-all / discard-all.
 */
export function ChangeReview() {
  const changes = useChanges((s) => s.changes);
  const save = useChanges((s) => s.save);
  const discard = useChanges((s) => s.discard);
  const saveSection = useChanges((s) => s.saveSection);
  const discardSection = useChanges((s) => s.discardSection);
  const saveAll = useChanges((s) => s.saveAll);
  const discardAll = useChanges((s) => s.discardAll);
  const [open, setOpen] = useState(true);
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
        className="panel glass glow-sm fixed bottom-4 right-4 z-[65] flex items-center gap-2 px-3 py-2 text-[12px] text-text"
        aria-label="Open change review"
      >
        <GitCompareArrows size={13} className="text-accent" />
        {changes.length} pending change{changes.length === 1 ? '' : 's'}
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
    <aside
      aria-label="Pending changes"
      className="panel glass animate-rise-in fixed bottom-4 right-4 z-[65] flex max-h-[70vh] w-96 flex-col overflow-hidden"
    >
      <header className="flex items-center justify-between gap-2 border-b border-border px-4 py-2.5">
        <div className="flex items-center gap-2">
          <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-[rgb(var(--accent-rgb)/0.12)] text-accent">
            <GitCompareArrows size={14} aria-hidden />
          </span>
          <div>
            <p className="text-[13px] font-medium">Change review</p>
            <p className="text-[10.5px] text-faint">Workspace / Pending modifications</p>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <span
            className="rounded-full border px-2 py-0.5 text-[10px]"
            style={{ color: 'var(--warn)', borderColor: 'var(--warn)' }}
          >
            {changes.length} pending
          </span>
          <button
            type="button"
            aria-label="Minimize change review"
            className="text-faint transition-colors hover:text-text"
            onClick={() => setOpen(false)}
          >
            <ChevronDown size={13} />
          </button>
        </div>
      </header>

      <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-3">
        <div className="flex items-center justify-between px-1">
          <p className="text-[13px] font-medium">Review your changes</p>
          <span className="rounded border border-border px-1.5 text-[10px] text-muted">
            {sections.length} sections
          </span>
        </div>

        {sections.map(([section, items]) => {
          const collapsed = collapsedSections.has(section);
          return (
            <section
              key={section}
              className="rounded-xl border border-border bg-[rgb(255_255_255_/_0.015)]"
              aria-label={section}
            >
              <header className="flex items-center gap-2 px-3 py-2">
                <span className="h-5 w-5 shrink-0 rounded-md border border-border bg-surface-2" aria-hidden />
                <div className="min-w-0 flex-1">
                  <p className="truncate text-[12.5px] font-medium">{section}</p>
                </div>
                <span
                  className="rounded-full border px-2 py-0.5 text-[10px]"
                  style={{ color: 'var(--warn)', borderColor: 'var(--warn)' }}
                >
                  {items.length} changes
                </span>
                <button
                  type="button"
                  aria-label={collapsed ? `Expand ${section}` : `Collapse ${section}`}
                  className="text-faint transition-colors hover:text-text"
                  onClick={() => toggleSection(section)}
                >
                  {collapsed ? <ChevronDown size={12} /> : <ChevronUp size={12} />}
                </button>
              </header>

              {!collapsed && (
                <div className="flex flex-col gap-1 border-t border-border/50 px-3 py-2">
                  {items.map((change) => {
                    const kind = KIND_STYLE[change.kind];
                    const detail =
                      change.before !== undefined && change.after !== undefined
                        ? `${change.before} → ${change.after}`
                        : (change.after ?? change.before ?? '');
                    return (
                      <div key={change.id} className="flex items-center gap-2 py-1">
                        <div className="min-w-0 flex-1">
                          <p className="flex items-center gap-1.5 text-[12px]">
                            <span className="truncate">{change.label}</span>
                            <span
                              className="rounded px-1 text-[8.5px] uppercase"
                              style={{ color: kind.color, background: kind.background }}
                            >
                              {kind.label}
                            </span>
                          </p>
                          {detail && <p className="truncate text-[10.5px] text-faint">{detail}</p>}
                        </div>
                        <button
                          type="button"
                          aria-label={`Accept ${change.label}`}
                          className="flex h-6 w-6 items-center justify-center rounded-full text-[#04120a] transition-transform hover:scale-105"
                          style={{ background: 'var(--good)' }}
                          onClick={() => void save(change.id)}
                        >
                          <Check size={12} />
                        </button>
                        <button
                          type="button"
                          aria-label={`Discard ${change.label}`}
                          className="flex h-6 w-6 items-center justify-center rounded-full text-white transition-transform hover:scale-105"
                          style={{ background: 'var(--bad)' }}
                          onClick={() => discard(change.id)}
                        >
                          <X size={12} />
                        </button>
                      </div>
                    );
                  })}
                  <div className="mt-1 flex items-center justify-between">
                    <button
                      type="button"
                      className="flex items-center gap-1 rounded-md px-2 py-1 text-[11px] font-medium text-[#04120a]"
                      style={{ background: 'var(--good)' }}
                      onClick={() => void saveSection(section)}
                    >
                      <Check size={11} /> Save changes
                    </button>
                    <button
                      type="button"
                      className="text-[11px]"
                      style={{ color: 'var(--bad)' }}
                      onClick={() => discardSection(section)}
                    >
                      Discard section
                    </button>
                  </div>
                </div>
              )}
            </section>
          );
        })}
      </div>

      <footer className="flex items-center justify-between gap-2 border-t border-border px-3 py-2">
        <button
          type="button"
          className="glow-sm flex flex-1 items-center justify-center gap-1.5 rounded-lg py-1.5 text-[12px] font-medium text-[#04120a]"
          style={{ background: 'var(--good)' }}
          onClick={() => void saveAll()}
        >
          <Check size={12} /> Save all
        </button>
        <button
          type="button"
          className="flex flex-1 items-center justify-center gap-1.5 rounded-lg border py-1.5 text-[12px]"
          style={{ borderColor: 'var(--bad)', color: 'var(--bad)' }}
          onClick={discardAll}
        >
          <Trash2 size={12} /> Discard all
        </button>
      </footer>
    </aside>
  );
}
