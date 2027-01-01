import { within } from '../../lang/say';
import { ArrowRight, ChevronDown, ChevronsDownUp, ChevronsUpDown, Info, MapPin, Minus, Plus, Sparkles, Wrench } from 'lucide-react';
import { AnimatePresence, motion, useReducedMotion } from 'motion/react';
import { Fragment, useMemo, useState } from 'react';
import type { ComponentType, ReactNode } from 'react';
import { CHANGELOG } from '../../data/changelog';
import { placeOfChange } from '../../data/changePlaces';
import type { ChangePlace } from '../../data/changePlaces';
import { CHANGE_KINDS, CHANGE_LABEL, formatReleaseDate } from '../../lib/changelog';
import type { ChangeKind, Release } from '../../lib/changelog';
import { cn } from '../../lib/cn';
import { springSoft } from '../../lib/motion';
import { goToChange } from '../../lib/goToChange';
import { movedIn } from '../../data/moved';
import { placeName } from '../app-shell/routes';
import { Button } from '../ui/Button';
import { EmptyState } from '../ui/Display';
import { SegmentedControl } from '../ui/SegmentedControl';
import { SHORT_NAME } from '../../lib/edition';

const KIND_STYLE: Record<ChangeKind, { color: string; icon: ComponentType<{ size?: number; 'aria-hidden'?: boolean }> }> = {
  new: { color: 'var(--accent)', icon: Plus },
  improved: { color: 'var(--cat-documents)', icon: Sparkles },
  fixed: { color: 'var(--good)', icon: Wrench },
  removed: { color: 'var(--bad)', icon: Minus },
};

/** Card wash hues, cycling per release like the reference's gradients. */
const WASHES = ['var(--accent)', 'var(--cat-audio)', 'var(--cat-documents)', 'var(--cat-images)', 'var(--cat-archives)'];

/** `code` spans become chips; everything else stays text. */
function RichText({ text }: { text: string }) {
  const parts = text.split(/(`[^`]+`)/g);
  return (
    <>
      {parts.map((part, index) =>
        part.startsWith('`') && part.endsWith('`') ? (
          <code key={index} className="code-chip">
            {part.slice(1, -1)}
          </code>
        ) : (
          <Fragment key={index}>{part}</Fragment>
        ),
      )}
    </>
  );
}

/** "1.1.0" → "11": the big faded number in the card corner. */
function badgeDigits(version: string): string {
  const [major = '0', minor = '0'] = version.split('.');
  return `${major}${minor}`;
}

function GoThere({ place, onGo }: { place: ChangePlace; onGo: (place: ChangePlace) => void }) {
  const where = placeName(place.view);
  return (
    <button
      type="button"
      onClick={() => onGo(place)}
      title={`Opens ${where}`}
      className="glass-pill group ml-auto inline-flex h-7 shrink-0 items-center gap-1.5 self-start whitespace-nowrap px-3 text-[11.5px] font-semibold text-text transition-colors hover:bg-[var(--hover)]"
    >
      Go there<span className="sr-only">: {place.spot ?? where}</span>
      <ArrowRight size={12} className="text-accent transition-transform group-hover:translate-x-0.5" aria-hidden />
    </button>
  );
}

/** What has another place since that version: where it was, and where it is. */
function MovedSection({ version, onGo }: { version: string; onGo: ((place: ChangePlace) => void) | undefined }) {
  const all = movedIn(version);
  if (all.length === 0) return null;
  return (
    <section aria-label="Moved">
      <h4 className="mb-2 flex items-center gap-2 text-[13.5px] font-semibold text-text">
        <span className="grid h-5 w-5 place-items-center rounded-md" style={{ background: 'color-mix(in srgb, var(--cat-images) 16%, transparent)', color: 'var(--cat-images)' }}>
          <MapPin size={12} aria-hidden />
        </span>
        Moved
        <span className="text-[11.5px] font-medium text-faint">{all.length}</span>
      </h4>
      <ul className="flex flex-col gap-1.5 pl-1">
        {all.map((item) => (
          <li key={item.id} className="flex flex-wrap items-center gap-x-2.5 gap-y-1 text-[12.5px] leading-relaxed text-muted">
            <span className="h-1.5 w-1.5 shrink-0 rounded-full" style={{ background: 'var(--cat-images)' }} aria-hidden />
            <b className="font-semibold text-text">{item.title}</b>
            <span>{placeName(item.from)}</span>
            <ArrowRight size={12} className="text-accent" aria-label="now" />
            <span className="text-text">{placeName(item.to.view)}</span>
            {onGo && <GoThere place={item.to} onGo={onGo} />}
          </li>
        ))}
      </ul>
    </section>
  );
}

/** What a version has changed. With `onGo`, whatever can be seen in the app has a button that leads there. */
export function ReleaseSections({ release, onGo }: { release: Release; onGo?: (place: ChangePlace) => void }) {
  return (
    <div className="flex flex-col gap-4">
      {release.intro && (
        <p className="selectable rounded-[var(--r-md)] px-4 py-3 text-[13px] font-medium leading-relaxed text-text" style={{ background: 'color-mix(in srgb, var(--accent) 12%, transparent)' }}>
          <RichText text={release.intro} />
        </p>
      )}
      <MovedSection version={release.version} onGo={onGo} />
      {CHANGE_KINDS.filter((kind) => release.changes[kind].length > 0).map((kind) => {
        const { color, icon: Icon } = KIND_STYLE[kind];
        return (
          <section key={kind} aria-label={CHANGE_LABEL[kind]}>
            <h4 className="mb-2 flex items-center gap-2 text-[13.5px] font-semibold text-text">
              <span className="grid h-5 w-5 place-items-center rounded-md" style={{ background: `color-mix(in srgb, ${color} 16%, transparent)`, color }}>
                <Icon size={12} aria-hidden />
              </span>
              {CHANGE_LABEL[kind]}
              <span className="text-[11.5px] font-medium text-faint">{release.changes[kind].length}</span>
            </h4>
            <ul className="flex flex-col gap-1.5 pl-1">
              {release.changes[kind].map((item, index) => {
                const place = onGo && placeOfChange(release.version, item);
                return (
                <li key={index} className="flex gap-2.5 text-[12.5px] leading-relaxed text-muted">
                  <span className="mt-[7px] h-1.5 w-1.5 shrink-0 rounded-full" style={{ background: color }} aria-hidden />
                  <span className="selectable">
                    <RichText text={item} />
                  </span>
                  {place && onGo && <GoThere place={place} onGo={onGo} />}
                </li>
                );
              })}
            </ul>
          </section>
        );
      })}
    </div>
  );
}

function Summary({ release }: { release: Release }) {
  return (
    <p className="flex flex-wrap gap-x-3 gap-y-1 text-[12px] text-muted">
      {CHANGE_KINDS.filter((kind) => release.changes[kind].length > 0).map((kind) => (
        <span key={kind} className="inline-flex items-center gap-1.5">
          <span className="h-1.5 w-1.5 rounded-full" style={{ background: KIND_STYLE[kind].color }} aria-hidden />
          {release.changes[kind].length} {within(CHANGE_LABEL[kind])}
        </span>
      ))}
    </p>
  );
}

function ReleaseCard({ release, index, open, onToggle, latest }: { release: Release; index: number; open: boolean; onToggle: () => void; latest: boolean }) {
  const wash = WASHES[index % WASHES.length] ?? 'var(--accent)';
  const bodyId = `release-${release.version}`;
  return (
    <motion.article
      layout
      initial={{ opacity: 0, y: 14 }}
      whileInView={{ opacity: 1, y: 0 }}
      viewport={{ once: true, margin: '-40px' }}
      transition={springSoft}
      className="panel glass relative overflow-hidden"
      style={{ borderRadius: 'var(--r-xl)' }}
      aria-labelledby={`${bodyId}-title`}
    >
      {/* Soft color wash on the right, like the reference cards. */}
      <span
        className="pointer-events-none absolute -right-24 -top-16 h-[120%] w-1/2 opacity-60 blur-3xl"
        style={{ background: `radial-gradient(closest-side, color-mix(in srgb, ${wash} 55%, transparent), transparent)` }}
        aria-hidden
      />
      {/* The whole header toggles; the chevron button is the keyboard and screen-reader control. */}
      <header
        onClick={onToggle}
        className={cn('relative flex cursor-pointer select-none items-center gap-3 overflow-hidden px-6 py-4 transition-colors hover:bg-[var(--hover)]', open && 'border-b border-border')}
      >
        <div className="min-w-0 flex-1">
          <h3 id={`${bodyId}-title`} className="flex items-center gap-2 font-display text-[19px] font-semibold tracking-tight text-text">
            Version {release.version}
            {latest && (
              <span className="rounded-full px-2 py-0.5 text-[10.5px] font-bold uppercase tracking-wider text-on-accent" style={{ background: 'var(--accent)' }}>
                Latest
              </span>
            )}
          </h3>
          {!open && (
            <div className="mt-1">
              <Summary release={release} />
            </div>
          )}
        </div>
        {/* Big faded number, clipped by the header like the reference. */}
        <span
          className="tabular pointer-events-none absolute -bottom-6 right-16 select-none font-display text-[76px] font-black leading-none tracking-tighter text-text opacity-[0.09]"
          aria-hidden
        >
          {badgeDigits(release.version)}
        </span>
        <button
          type="button"
          onClick={(event) => {
            // The header handles the click too; don't toggle twice.
            event.stopPropagation();
            onToggle();
          }}
          aria-expanded={open}
          aria-controls={bodyId}
          aria-label={open ? `Collapse version ${release.version}` : `Expand version ${release.version}`}
          className="icon-btn relative h-8 w-8 shrink-0"
        >
          <motion.span animate={{ rotate: open ? 180 : 0 }} transition={springSoft} className="grid place-items-center">
            <ChevronDown size={17} aria-hidden />
          </motion.span>
        </button>
      </header>
      <AnimatePresence initial={false}>
        {open && (
          <motion.div
            id={bodyId}
            key="body"
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: 'auto', opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            transition={springSoft}
            className="relative overflow-hidden"
          >
            <div className="px-6 py-5">
              <ReleaseSections release={release} onGo={goToChange} />
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </motion.article>
  );
}

/** Dashed timeline with a glowing pulse that travels down once. */
function TimelineRail({ count }: { count: number }) {
  const reduced = useReducedMotion();
  return (
    <div className="pointer-events-none absolute bottom-6 left-[163px] top-6 hidden w-px md:block" aria-hidden>
      <div className="absolute inset-0" style={{ backgroundImage: 'linear-gradient(var(--border-strong) 55%, transparent 0)', backgroundSize: '1px 9px' }} />
      {!reduced && (
        <motion.div
          className="absolute left-1/2 top-0 h-24 w-[3px] -translate-x-1/2 rounded-full"
          style={{ background: 'linear-gradient(transparent, rgb(var(--accent-rgb) / 0.9), transparent)', boxShadow: '0 0 12px rgb(var(--accent-rgb) / 0.6)' }}
          initial={{ y: 0, opacity: 0 }}
          animate={{ y: Math.min(count, 5) * 160, opacity: [0, 1, 1, 0] }}
          transition={{ duration: 4, ease: 'linear', opacity: { duration: 4, times: [0, 0.1, 0.8, 1] } }}
        />
      )}
    </div>
  );
}

function Banner({ children }: { children: ReactNode }) {
  return (
    <section className="panel glass liquid relative overflow-hidden" style={{ borderRadius: 'var(--r-xl)' }} aria-label="What's new">
      <div className="relative h-36 overflow-hidden">
        {/* Soft colors standing in for the reference artwork: gradients, which need no blur. */}
        <div
          className="absolute inset-0 opacity-70"
          style={{
            background: [
              ['var(--accent)', '18%'],
              ['var(--cat-images)', '44%'],
              ['var(--cat-audio)', '68%'],
              ['var(--cat-documents)', '90%'],
            ]
              .map(([color, left]) => `radial-gradient(ellipse 24% 110% at ${left} 20%, ${color}, transparent)`)
              .join(', '),
          }}
          aria-hidden
        />
        <h2 className="relative grid h-full place-items-center font-display text-[34px] font-bold tracking-tight text-text">What's new?</h2>
      </div>
      <div className="relative flex flex-wrap items-center gap-3 border-t border-border px-6 py-3.5">{children}</div>
    </section>
  );
}

/**
 * Changelog timeline: releases from CHANGELOG.md, dates on the left of an
 * animated rail, collapsible cards grouped as New / Improved / Fixed / Removed.
 */
export function ChangelogPage() {
  const years = useMemo(() => [...new Set(CHANGELOG.map((release) => release.date.slice(0, 4)).filter(Boolean))], []);
  const [year, setYear] = useState<string>('all');
  const [open, setOpen] = useState<Set<string>>(() => new Set(CHANGELOG.slice(0, 1).map((release) => release.version)));
  const shown = CHANGELOG.filter((release) => year === 'all' || release.date.startsWith(year));
  const allOpen = shown.length > 0 && shown.every((release) => open.has(release.version));

  const toggle = (version: string) =>
    setOpen((current) => {
      const next = new Set(current);
      if (next.has(version)) next.delete(version);
      else next.add(version);
      return next;
    });

  return (
    <div className="flex flex-col gap-6">
      <Banner>
        <Info size={15} className="shrink-0 text-faint" aria-hidden />
        <p className="flex-1 text-[12.5px] italic text-muted">
          A changelog of the latest <span className="font-semibold not-italic text-text">{SHORT_NAME}</span> feature releases, improvements and fixes.
        </p>
        {years.length > 1 && (
          <SegmentedControl
            label="Year"
            size="sm"
            value={year}
            onChange={setYear}
            options={[{ value: 'all', label: 'All' }, ...years.map((value) => ({ value, label: `Changelog in ${value}` }))]}
          />
        )}
        {years.length === 1 && <span className="glass-pill px-3 py-1 text-[12px] font-medium text-text">Changelog in {years[0]}</span>}
        <Button
          size="sm"
          variant="secondary"
          icon={allOpen ? ChevronsDownUp : ChevronsUpDown}
          onClick={() => setOpen(allOpen ? new Set() : new Set(shown.map((release) => release.version)))}
        >
          {allOpen ? 'Collapse all' : 'Expand all'}
        </Button>
      </Banner>

      {shown.length === 0 ? (
        <EmptyState icon={Info} title="No releases yet" description="Add a section to CHANGELOG.md and rebuild." />
      ) : (
        <ol className="relative flex flex-col gap-6">
          <TimelineRail count={shown.length} />
          {shown.map((release, index) => (
            <li key={release.version} className="grid grid-cols-1 gap-3 md:grid-cols-[150px_28px_minmax(0,1fr)] md:gap-0">
              <div className="flex items-start pt-5 md:justify-end md:pr-4">
                <time dateTime={release.date} className={cn('text-[12.5px]', index === 0 ? 'font-semibold text-text' : 'text-muted')}>
                  {formatReleaseDate(release.date) || 'Undated'}
                </time>
              </div>
              <div className="relative hidden justify-center pt-[22px] md:flex" aria-hidden>
                <span
                  className="relative z-10 h-3 w-3 rounded-full border-2"
                  style={{ borderColor: index === 0 ? 'var(--accent)' : 'var(--border-strong)', background: index === 0 ? 'var(--accent)' : 'var(--surface-2)', boxShadow: index === 0 ? '0 0 10px rgb(var(--accent-rgb) / 0.7)' : undefined }}
                />
              </div>
              <ReleaseCard release={release} index={index} open={open.has(release.version)} onToggle={() => toggle(release.version)} latest={index === 0} />
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}
