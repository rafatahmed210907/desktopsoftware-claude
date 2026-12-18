import { ChevronDown, PanelLeftClose, PanelLeftOpen } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { useEffect, useRef, useState } from 'react';
import { cn } from '../../lib/cn';
import { formatBytes } from '../../lib/format';
import { GRADE_LABEL, GRADE_TONE } from '../../lib/health';
import { springSnappy, springSoft } from '../../lib/motion';
import { useHealth } from '../../lib/useHealth';
import { totalJunk, useInsights } from '../../stores/insightsStore';
import { useUnreadCount } from '../../stores/notificationStore';
import { useSettingsStore } from '../../stores/settingsStore';
import { useUiStore } from '../../stores/uiStore';
import type { ViewId } from '../../types/models';
import { GROUP_LABEL, GROUP_ORDER, ROUTES, routeFor } from '../app-shell/routes';
import type { RouteDef, RouteGroup } from '../app-shell/routes';
import { Badge } from '../ui/Display';
import { RingGauge } from '../ui/RingGauge';
import { Tooltip } from '../ui/Tooltip';

const WIDE = 248;
const NARROW = 72;
const PEEK_CLOSE_MS = 350;

function useBadges(): Partial<Record<ViewId, string>> {
  const unread = useUnreadCount();
  const junk = totalJunk(useInsights((s) => s.junk));
  const update = useInsights((s) => s.update);
  const badges: Partial<Record<ViewId, string>> = {};
  if (unread > 0) badges.notifications = unread > 99 ? '99+' : String(unread);
  if (junk !== null && junk > 100 * 1024 * 1024) badges.cleaner = formatBytes(junk);
  if (update?.available) badges.updater = 'New';
  return badges;
}

/** Text that fades out while the rail narrows, so labels never wrap mid-animation. */
function Label({ show, children, className }: { show: boolean; children: React.ReactNode; className?: string }) {
  return (
    <AnimatePresence initial={false}>
      {show && (
        <motion.span
          initial={{ opacity: 0, x: -4 }}
          animate={{ opacity: 1, x: 0, transition: { delay: 0.06, duration: 0.16 } }}
          exit={{ opacity: 0, transition: { duration: 0.06 } }}
          className={cn('truncate whitespace-nowrap', className)}
        >
          {children}
        </motion.span>
      )}
    </AnimatePresence>
  );
}

function NavItem({ route, expanded, active, badge, onSelect }: { route: RouteDef; expanded: boolean; active: boolean; badge: string | undefined; onSelect: () => void }) {
  const Icon = route.icon;
  const button = (
    <button
      type="button"
      onClick={onSelect}
      aria-current={active ? 'page' : undefined}
      aria-label={expanded ? undefined : route.label}
      className={cn(
        'relative flex h-9 w-full items-center gap-3 rounded-[12px] text-left text-[13px] font-medium outline-none transition-colors',
        expanded ? 'px-3' : 'justify-center px-0',
        active ? 'text-text' : 'text-muted hover:bg-[var(--hover)] hover:text-text',
      )}
    >
      {active && (
        <motion.span
          layoutId="nav-active-pill"
          transition={springSnappy}
          className="liquid absolute inset-0 rounded-[12px]"
          style={{ background: 'var(--surface-2)', border: '1px solid var(--glass-border)' }}
          aria-hidden
        >
          <span className="absolute left-0 top-1/2 h-4 w-[3px] -translate-y-1/2 rounded-r-full bg-accent glow-sm" />
        </motion.span>
      )}
      <Icon size={17} strokeWidth={active ? 2.2 : 1.8} className={cn('relative shrink-0', active && 'text-accent')} aria-hidden />
      <Label show={expanded} className="relative flex-1">
        {route.label}
      </Label>
      {expanded && route.soon && (
        <span className="relative rounded-full px-1.5 text-[9.5px] font-semibold uppercase tracking-wider text-faint" style={{ background: 'var(--surface-sunken)' }}>
          Soon
        </span>
      )}
      {badge && expanded && (
        <Badge tone={route.id === 'notifications' ? 'accent' : 'neutral'} className="relative">
          {badge}
        </Badge>
      )}
      {badge && !expanded && <span className="absolute right-3 top-2 h-1.5 w-1.5 rounded-full bg-accent" aria-hidden />}
    </button>
  );
  return expanded ? button : (
    <Tooltip content={badge ? `${route.label} · ${badge}` : route.label} side="right">
      {button}
    </Tooltip>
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

/**
 * Floating glass navigation rail. Pinned wide or narrow (Settings >
 * sidebar), and when narrow with auto-hide on it peeks open over the
 * content on hover. The active pill glides between items.
 */
export function Sidebar() {
  const view = useUiStore((s) => s.view);
  const navigate = useUiStore((s) => s.navigate);
  const peek = useUiStore((s) => s.sidebarPeek);
  const setPeek = useUiStore((s) => s.setSidebarPeek);
  const settings = useSettingsStore((s) => s.settings);
  const update = useSettingsStore((s) => s.update);
  const badges = useBadges();
  const [closedGroups, setClosedGroups] = useState<Set<RouteGroup>>(new Set());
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

  const toggleGroup = (group: RouteGroup) =>
    setClosedGroups((current) => {
      const next = new Set(current);
      if (next.has(group)) next.delete(group);
      else next.add(group);
      return next;
    });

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
        <div className="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto overflow-x-hidden pr-0.5">
          {GROUP_ORDER.map((group) => {
            const routes = ROUTES.filter((route) => route.group === group);
            const open = !closedGroups.has(group) || !expanded;
            return (
              <div key={group} className="flex flex-col gap-0.5">
                {group !== 'home' &&
                  (expanded ? (
                    <button
                      type="button"
                      onClick={() => toggleGroup(group)}
                      aria-expanded={open}
                      className="mt-3 flex h-6 items-center justify-between rounded-md px-3 text-faint transition-colors hover:text-muted"
                    >
                      <span className="label-caps">{GROUP_LABEL[group]}</span>
                      <motion.span animate={{ rotate: open ? 0 : -90 }} transition={springSnappy}>
                        <ChevronDown size={12} aria-hidden />
                      </motion.span>
                    </button>
                  ) : (
                    <div className="mx-auto my-2 h-px w-6" style={{ background: 'var(--border)' }} />
                  ))}
                <AnimatePresence initial={false}>
                  {open && (
                    <motion.div
                      initial={{ height: 0, opacity: 0 }}
                      animate={{ height: 'auto', opacity: 1 }}
                      exit={{ height: 0, opacity: 0 }}
                      transition={springSoft}
                      className="flex flex-col gap-0.5 overflow-hidden"
                    >
                      {routes.map((route) => (
                        <NavItem
                          key={route.id}
                          route={route}
                          expanded={expanded}
                          active={view === route.id}
                          badge={badges[route.id]}
                          onSelect={() => select(route.id)}
                        />
                      ))}
                    </motion.div>
                  )}
                </AnimatePresence>
              </div>
            );
          })}
        </div>

        <div className="mt-2 flex flex-col gap-1.5 border-t border-border pt-2.5">
          <HealthCard expanded={expanded} />
          <NavItem route={routeFor('settings')} expanded={expanded} active={view === 'settings'} badge={undefined} onSelect={() => select('settings')} />
          <button
            type="button"
            onClick={() => {
              setPeek(false);
              void update({ sidebarCollapsed: !collapsed });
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
