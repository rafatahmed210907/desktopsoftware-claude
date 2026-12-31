import { ChevronDown, Gauge, HardDrive, History, LayoutGrid, PanelLeftClose, PanelLeftOpen, PanelsTopLeft, Rocket, ShieldCheck, SlidersHorizontal, Trash2, Wrench } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { useEffect, useRef, useState } from 'react';
import { cn } from '../../lib/cn';
import { formatBytes } from '../../lib/format';
import { GRADE_LABEL, GRADE_TONE } from '../../lib/health';
import { springSnappy, springSoft } from '../../lib/motion';
import { useHealth } from '../../lib/useHealth';
import { totalJunk, useInsights } from '../../stores/insightsStore';
import { useUnreadCount } from '../../stores/notificationStore';
import { saveSettings, useSettingsStore } from '../../stores/settingsStore';
import { issueCount, updateCount, useDriverStore } from '../../stores/driverStore';
import { useUiStore } from '../../stores/uiStore';
import { WidgetsLogo } from '../widgets/WidgetsLogo';
import { WidgetNav, WidgetsCard } from './WidgetNav';
import { Label, NavItem } from './NavItem';
import type { ViewId } from '../../types/models';
import { GROUP_LABEL, GROUP_ORDER, ROUTES, routeFor } from '../app-shell/routes';
import type { AppMode, RouteDef, RouteGroup } from '../app-shell/routes';
import { Badge } from '../ui/Display';
import { RingGauge } from '../ui/RingGauge';
import { useNewOn } from '../../stores/highlights';
import { NewCount } from '../ui/NewMark';
import { Tooltip } from '../ui/Tooltip';

const WIDE = 248;
const NARROW = 72;
const PEEK_CLOSE_MS = 350;

function useBadges(): Partial<Record<ViewId, string>> {
  const unread = useUnreadCount();
  const junk = totalJunk(useInsights((s) => s.junk));
  const update = useInsights((s) => s.update);
  const skipped = useSettingsStore((s) => s.settings?.skippedVersion);
  const badges: Partial<Record<ViewId, string>> = {};
  if (unread > 0) badges.notifications = unread > 99 ? '99+' : String(unread);
  if (junk !== null && junk > 100 * 1024 * 1024) badges.cleaner = formatBytes(junk);
  if (update?.available && update.available.version !== skipped) badges.updater = 'New';
  return badges;
}

/** Icon for each expandable group's parent row. */
const GROUP_ICON: Record<RouteGroup, typeof Gauge> = {
  home: LayoutGrid,
  monitor: Gauge,
  storage: HardDrive,
  clean: Trash2,
  optimize: SlidersHorizontal,
  activity: History,
  drivers: Rocket,
  care: ShieldCheck,
  desktop: PanelsTopLeft,
  see: PanelsTopLeft,
  open: PanelsTopLeft,
  work: PanelsTopLeft,
  system: Wrench,
};

/**
 * A page under an expanded group, hanging off the group's tree line: a
 * rounded elbow joins it to the vertical line, which continues past every
 * child but the last. The active page gets a soft filled pill that runs to
 * the panel's right edge.
 */
function TreeChild({ route, last, active, badge, onSelect }: { route: RouteDef; last: boolean; active: boolean; badge: string | undefined; onSelect: () => void }) {
  const fresh = useNewOn({ view: route.id });
  return (
    <li className="relative pl-[18px]">
      {!last && <span aria-hidden className="absolute bottom-0 left-0 top-0 w-px" style={{ background: 'var(--tree-line)' }} />}
      <span
        aria-hidden
        className="absolute left-0 top-0 h-1/2 w-[12px] rounded-bl-[8px] border-b border-l"
        style={{ borderColor: 'var(--tree-line)' }}
      />
      <button
        type="button"
        onClick={onSelect}
        aria-current={active ? 'page' : undefined}
        className={cn(
          'relative -mr-2.5 flex h-9 w-[calc(100%+10px)] items-center gap-2 rounded-l-[11px] pl-3 pr-4 text-left text-[13px] outline-none transition-colors',
          active ? 'font-semibold text-text' : 'font-medium text-muted hover:text-text',
          fresh > 0 && 'is-new',
        )}
      >
        {active && (
          <motion.span
            layoutId="nav-active-pill"
            transition={springSnappy}
            className="absolute inset-0 rounded-l-[11px]"
            style={{ background: 'var(--surface-2)', borderTop: '1px solid var(--glass-border)', borderBottom: '1px solid var(--glass-border)', borderLeft: '1px solid var(--glass-border)' }}
            aria-hidden
          />
        )}
        <span className="relative flex-1 truncate">{route.label}</span>
        <NewCount count={fresh} className="relative" />
        {route.soon && (
          <span className="relative rounded-full px-1.5 text-[9.5px] font-semibold uppercase tracking-wider text-faint" style={{ background: 'var(--surface-sunken)' }}>
            Soon
          </span>
        )}
        {badge && (
          <Badge tone={route.id === 'notifications' ? 'accent' : 'neutral'} className="relative">
            {badge}
          </Badge>
        )}
      </button>
    </li>
  );
}

function HealthCard({ expanded }: { expanded: boolean }) {
  const health = useHealth();
  const navigate = useUiStore((s) => s.navigate);
  const loaded = useInsights((s) => s.loadedAtMs !== null);
  return (
    <button
      type="button"
      onClick={() => navigate('dashboard')}
      aria-label={`PC health ${health.score} of 100, ${GRADE_LABEL[health.grade]}`}
      className={cn('flex w-full items-center gap-3 rounded-[16px] p-2 text-left transition-colors hover:bg-[var(--hover)]', !expanded && 'justify-center')}
      style={{ background: expanded ? 'var(--surface-sunken)' : undefined }}
    >
      <RingGauge value={loaded ? health.score : null} size={38} stroke={4.5} tone={GRADE_TONE[health.grade]} label="PC health">
        <span className="tabular text-[11px] font-bold text-text">{loaded ? health.score : '–'}</span>
      </RingGauge>
      <Label show={expanded} className="flex min-w-0 flex-col">
        <span className="text-[12px] font-semibold text-text">PC health</span>
        <span className="text-[11px] text-muted">
          {loaded ? `${GRADE_LABEL[health.grade]}${health.issues.length ? ` · ${health.issues.length} to fix` : ''}` : 'Checking…'}
        </span>
      </Label>
    </button>
  );
}

/** New things on the pages of a group that is closed. */
function GroupCount({ views }: { views: ViewId[] }) {
  return <NewCount count={useNewOn({ views })} />;
}

/** `short` is what fits on the button; `label` is the full name. */
const MODES: { mode: AppMode; label: string; short: string; icon: typeof LayoutGrid }[] = [
  { mode: 'utility', label: 'Utility', short: 'Utility', icon: LayoutGrid },
  { mode: 'drivers', label: 'Driver Updater', short: 'Drivers', icon: Rocket },
  { mode: 'widgets', label: 'Widgets', short: 'Widgets', icon: PanelsTopLeft },
];
/** About how wide a word is, in letters. Those of Japanese, Korean and Chinese are twice as wide. */
const widthOf = (word: string) => [...word].reduce((sum, letter) => sum + (letter > '\u2fff' ? 1.9 : 1), 0);
/** Those this edition has pages for. */
const HERE = MODES.filter(({ mode }) => ROUTES.some((route) => route.mode === mode));

/**
 * Utility / Driver Updater / Widgets switch. Wide: a pill with the labels and
 * a gliding thumb. Narrow: stacked icon buttons with the same thumb.
 */
function ModeSwitch({ expanded }: { expanded: boolean }) {
  const fresh = { utility: useNewOn({ mode: 'utility' }), drivers: useNewOn({ mode: 'drivers' }), widgets: useNewOn({ mode: 'widgets' }) };
  const mode = useUiStore((s) => s.mode);
  const switchMode = useUiStore((s) => s.switchMode);
  // Longer words take the room of the signs.
  const roomy = HERE.reduce((sum, { short }) => sum + widthOf(short), 0) <= 21;
  const driverIssues = issueCount(useDriverStore((s) => s.report));
  return (
    <div
      role="radiogroup"
      aria-label="App section"
      className={cn('relative mb-1 flex gap-1 rounded-[14px] p-1', expanded ? 'flex-row' : 'flex-col')}
      style={{ background: 'var(--surface-sunken)' }}
    >
      {HERE.map(({ mode: value, label, short, icon: Icon }) => {
        const active = mode === value;
        const button = (
          <button
            key={value}
            type="button"
            role="radio"
            aria-checked={active}
            aria-label={fresh[value] > 0 ? `${label}, ${fresh[value]} new` : label}
            title={expanded && (short !== label || !roomy) ? label : undefined}
            onClick={() => switchMode(value)}
            className={cn(
              'relative flex min-w-0 items-center justify-center gap-1 rounded-[10px] text-[11.5px] font-semibold outline-none transition-colors',
              // Row (wide): share the width. Column (collapsed rail): a fixed
              // full-width button; flex-1 there would zero its height.
              expanded ? cn('h-8', roomy ? 'flex-1' : 'flex-auto px-1') : 'h-9 w-full shrink-0',
              active ? 'text-text' : 'text-faint hover:text-text',
              fresh[value] > 0 && 'is-new',
            )}
          >
            {active && (
              <motion.span
                layoutId="mode-thumb"
                transition={springSnappy}
                className="absolute inset-0 rounded-[10px]"
                style={{ background: 'var(--surface-2)', border: '1px solid var(--glass-border)' }}
                aria-hidden
              />
            )}
            {expanded && !roomy ? null : value === 'widgets' ? (
              <WidgetsLogo size={16} className={cn('relative transition-opacity', !active && 'opacity-70')} />
            ) : (
              <Icon size={14} strokeWidth={active ? 2.2 : 1.9} className={cn('relative shrink-0', active && 'text-accent')} aria-hidden />
            )}
            {expanded && <span className="relative truncate">{short}</span>}
            <NewCount count={fresh[value]} className="absolute -right-1 -top-1.5 z-10" />
            {value === 'drivers' && driverIssues > 0 && fresh.drivers === 0 && <span className="absolute right-1.5 top-1.5 h-1.5 w-1.5 rounded-full bg-accent" aria-hidden />}
          </button>
        );
        return expanded ? (
          button
        ) : (
          <Tooltip key={value} content={label} side="right">
            {button}
          </Tooltip>
        );
      })}
    </div>
  );
}

/** Bottom card in Driver Updater mode: the result of the last scan. */
function DriverCard({ expanded }: { expanded: boolean }) {
  const navigate = useUiStore((s) => s.navigate);
  const report = useDriverStore((s) => s.report);
  const phase = useDriverStore((s) => s.phase);
  const loadLast = useDriverStore((s) => s.loadLast);
  useEffect(() => {
    void loadLast();
  }, [loadLast]);
  const updates = updateCount(report);
  const issues = issueCount(report);
  const total = report?.items.length ?? 0;
  const score = report?.online ? Math.round(((total - Math.min(issues, total)) / Math.max(total, 1)) * 100) : null;
  // Without Windows Update nobody knows whether there are updates.
  const unknown = report !== null && !report.online;
  let status = `${updates} update${updates === 1 ? '' : 's'} · ${issues - updates} other`;
  if (phase === 'scanning') status = 'Scanning…';
  else if (!report) status = 'Not scanned yet';
  else if (unknown) status = issues === 0 ? 'Could not check for updates' : `${issues} to fix · updates not checked`;
  else if (issues === 0) status = 'All drivers up to date';
  return (
    <button
      type="button"
      onClick={() => navigate('driverScan')}
      aria-label={`Drivers: ${status}`}
      className={cn('flex w-full items-center gap-3 rounded-[16px] p-2 text-left transition-colors hover:bg-[var(--hover)]', !expanded && 'justify-center')}
      style={{ background: expanded ? 'var(--surface-sunken)' : undefined }}
    >
      <RingGauge value={score} size={38} stroke={4.5} tone={issues === 0 && !unknown ? 'good' : 'warn'} label="Driver health">
        <span className="tabular text-[11px] font-bold text-text">{report && !(unknown && issues === 0) ? issues || '✓' : '–'}</span>
      </RingGauge>
      <Label show={expanded} className="flex min-w-0 flex-col">
        <span className="text-[12px] font-semibold text-text">Drivers</span>
        <span className="truncate text-[11px] text-muted">{status}</span>
      </Label>
    </button>
  );
}

/** Which way a section slides in: from the side of its button. */
const slideOf = (mode: AppMode) => (mode === 'utility' ? -14 : 14);

/**
 * Floating glass navigation rail. Pinned wide or narrow (Settings >
 * sidebar), and when narrow with auto-hide on it peeks open over the
 * content on hover. The active pill glides between items.
 */
export function Sidebar() {
  const view = useUiStore((s) => s.view);
  const mode = useUiStore((s) => s.mode);
  const navigate = useUiStore((s) => s.navigate);
  const peek = useUiStore((s) => s.sidebarPeek);
  const setPeek = useUiStore((s) => s.setSidebarPeek);
  const settings = useSettingsStore((s) => s.settings);
  const badges = useBadges();
  const [toggled, setToggled] = useState<Map<RouteGroup, boolean>>(new Map());
  const closeTimer = useRef<number | undefined>(undefined);

  const collapsed = settings?.sidebarCollapsed ?? false;
  const autoPeek = settings?.autoHideSidebar ?? true;
  const expanded = !collapsed || peek;

  useEffect(() => () => window.clearTimeout(closeTimer.current), []);

  const startPeek = () => {
    window.clearTimeout(closeTimer.current);
    if (collapsed && autoPeek) setPeek(true);
  };
  const endPeek = () => {
    window.clearTimeout(closeTimer.current);
    closeTimer.current = window.setTimeout(() => setPeek(false), PEEK_CLOSE_MS);
  };

  // The group holding the current page is open unless the user closed it;
  // other groups are closed unless the user opened them.
  const activeGroup = routeFor(view).group;
  const isOpen = (group: RouteGroup) => toggled.get(group) ?? group === activeGroup;
  const toggleGroup = (group: RouteGroup) =>
    setToggled((current) => new Map(current).set(group, !(current.get(group) ?? group === activeGroup)));

  const select = (id: ViewId) => {
    navigate(id);
    setPeek(false);
  };

  return (
    // The placeholder reserves the pinned width; the rail itself can be
    // wider while peeking, floating over the page instead of reflowing it.
    <motion.div className="relative shrink-0" animate={{ width: collapsed ? NARROW + 12 : WIDE + 12 }} transition={springSoft} initial={false}>
      <motion.nav
        aria-label="Primary"
        initial={false}
        animate={{ width: expanded ? WIDE : NARROW }}
        transition={springSoft}
        onMouseEnter={startPeek}
        onMouseLeave={endPeek}
        className={cn('panel glass absolute bottom-3 left-3 top-1 z-20 flex flex-col overflow-hidden p-2.5', peek && collapsed && 'glass-raised')}
        style={{ borderRadius: 'var(--r-lg)' }}
      >
        <ModeSwitch expanded={expanded} />
        {/* The sidebars cross-fade with a short slide toward the mode. */}
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={mode}
            initial={{ opacity: 0, x: slideOf(mode) }}
            animate={{ opacity: 1, x: 0, transition: { duration: 0.22, ease: [0.22, 1, 0.36, 1] } }}
            exit={{ opacity: 0, x: -slideOf(mode), transition: { duration: 0.14 } }}
            className={cn(
              'flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto overflow-x-hidden',
              // The narrow rail has no room for a scrollbar; it still scrolls.
              expanded ? 'pr-0.5' : '[scrollbar-width:none] [&::-webkit-scrollbar]:hidden',
            )}
          >
          {mode === 'widgets' && <WidgetNav view={view} expanded={expanded} onSelect={select} />}
          {mode !== 'widgets' && GROUP_ORDER[mode].map((group) => {
            const routes = ROUTES.filter((route) => route.group === group);
            // Top-level pages (Dashboard) and the narrow rail are flat lists.
            if (group === 'home' || !expanded) {
              return (
                <div key={group} className="flex flex-col gap-0.5">
                  {group !== 'home' && <div className="mx-auto my-2 h-px w-6" style={{ background: 'var(--border)' }} />}
                  {routes.map((route) => (
                    <NavItem key={route.id} route={route} expanded={expanded} active={view === route.id} badge={badges[route.id]} onSelect={() => select(route.id)} />
                  ))}
                </div>
              );
            }
            const open = isOpen(group);
            const GroupIcon = GROUP_ICON[group];
            const containsActive = routes.some((route) => route.id === view);
            return (
              <div key={group} className="flex flex-col">
                <button
                  type="button"
                  onClick={() => toggleGroup(group)}
                  aria-expanded={open}
                  className={cn(
                    'flex h-9 items-center gap-3 rounded-[12px] px-3 text-left text-[13px] font-medium transition-colors hover:bg-[var(--hover)]',
                    containsActive ? 'text-text' : 'text-muted hover:text-text',
                  )}
                >
                  <GroupIcon size={17} strokeWidth={1.9} className={cn('shrink-0', containsActive && 'text-accent')} aria-hidden />
                  <span className="flex-1 truncate">{GROUP_LABEL[group]}</span>
                  {!open && <GroupCount views={routes.map((route) => route.id)} />}
                  <motion.span animate={{ rotate: open ? 180 : 0 }} transition={springSnappy} className="text-faint">
                    <ChevronDown size={14} aria-hidden />
                  </motion.span>
                </button>
                <AnimatePresence initial={false}>
                  {open && (
                    <motion.ul
                      initial={{ height: 0, opacity: 0 }}
                      animate={{ height: 'auto', opacity: 1 }}
                      exit={{ height: 0, opacity: 0 }}
                      transition={springSoft}
                      className="ml-[20px] overflow-hidden py-0.5"
                    >
                      {routes.map((route, index) => (
                        <TreeChild
                          key={route.id}
                          route={route}
                          last={index === routes.length - 1}
                          active={view === route.id}
                          badge={badges[route.id]}
                          onSelect={() => select(route.id)}
                        />
                      ))}
                    </motion.ul>
                  )}
                </AnimatePresence>
              </div>
            );
          })}
          </motion.div>
        </AnimatePresence>

        <div className="mt-2 flex flex-col gap-1.5 border-t border-border pt-2.5">
          <AnimatePresence mode="wait" initial={false}>
            <motion.div key={mode} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.15 }}>
              {mode === 'drivers' ? <DriverCard expanded={expanded} /> : mode === 'widgets' ? <WidgetsCard expanded={expanded} /> : <HealthCard expanded={expanded} />}
            </motion.div>
          </AnimatePresence>
          <NavItem route={routeFor('settings')} expanded={expanded} active={view === 'settings'} badge={undefined} onSelect={() => select('settings')} />
          <button
            type="button"
            onClick={() => {
              setPeek(false);
              void saveSettings({ sidebarCollapsed: !collapsed });
            }}
            aria-label={collapsed ? 'Pin sidebar open' : 'Collapse sidebar'}
            className={cn('flex h-8 items-center gap-3 rounded-[10px] text-[12px] text-faint transition-colors hover:bg-[var(--hover)] hover:text-text', expanded ? 'px-3' : 'justify-center')}
          >
            {collapsed ? <PanelLeftOpen size={16} aria-hidden /> : <PanelLeftClose size={16} aria-hidden />}
            <Label show={expanded}>{collapsed ? 'Pin open' : 'Collapse'}</Label>
          </button>
        </div>
      </motion.nav>
    </motion.div>
  );
}
