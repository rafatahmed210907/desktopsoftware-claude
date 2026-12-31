import { locale } from '../../lang/say';
import { AlertTriangle, ArchiveRestore, Boxes, Check, Globe, HardDrive, MonitorCog, RefreshCw, ShieldAlert, ShieldCheck, Sparkles, Trash2 } from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import { motion } from 'motion/react';
import { useCallback, useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { cn } from '../../lib/cn';
import { formatBytes } from '../../lib/format';
import { useUndoCount } from '../../lib/undo';
import { staggerChildren } from '../../lib/motion';
import { useInsights } from '../../stores/insightsStore';
import { notify } from '../../stores/notificationStore';
import { useUiStore } from '../../stores/uiStore';
import { CLEAN_GROUPS, CLEAN_TARGETS } from '../../types/maintenance';
import type { CleanGroup, CleanPlan, CleanReport, CleanTarget } from '../../types/maintenance';
import { AnimatedNumber } from '../ui/AnimatedNumber';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';
import { Skeleton } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { STORE } from '../../lib/edition';

/** Categories preselected after a scan: safe, regenerable, no admin needed. */
const DEFAULT_SELECTED: CleanTarget[] = ['userTemp', 'thumbnailCache', 'chromeCache', 'edgeCache', 'braveCache', 'firefoxCache', 'operaCache', 'shaderCache', 'crashDumps'];

const GROUP_ICON: Record<CleanGroup, LucideIcon> = { system: HardDrive, browsers: Globe, graphics: MonitorCog, windows: RefreshCw, apps: Boxes };

/** Bento placement: the four main groups share a row; Apps sits beside Quarantine. */
// Without the Windows group three share the row.
const GROUP_SPAN: Record<CleanGroup, string> = {
  system: STORE ? 'xl:col-span-4' : 'xl:col-span-3',
  browsers: STORE ? 'xl:col-span-4' : 'xl:col-span-3',
  graphics: STORE ? 'xl:col-span-4' : 'xl:col-span-3',
  windows: 'xl:col-span-3',
  apps: 'xl:col-span-6',
};

function failedCount(report: CleanReport): number {
  return report.receipts.filter((receipt) => receipt.status.status === 'failed').length;
}

/**
 * Cleaner: scan every category in parallel, pick what to clean, review the
 * total, then clean. Files go to quarantine (restorable for 30 days); the
 * Recycle Bin is the one category that can't be undone, and says so.
 */
export function CleanerPage() {
  const [plans, setPlans] = useState<Map<CleanTarget, CleanPlan>>(new Map());
  const [scanning, setScanning] = useState<Set<CleanTarget>>(new Set());
  const [selected, setSelected] = useState<Set<CleanTarget>>(new Set(DEFAULT_SELECTED));
  const [elevated, setElevated] = useState(false);
  const [reviewing, setReviewing] = useState(false);
  const [cleaning, setCleaning] = useState(false);
  const [lastReports, setLastReports] = useState<CleanReport[] | null>(null);
  const refreshJunk = useInsights((s) => s.refreshJunk);
  const navigate = useUiStore((s) => s.navigate);

  const scanOne = useCallback(async (target: CleanTarget) => {
    setScanning((current) => new Set(current).add(target));
    try {
      const plan = await invoke<CleanPlan>('clean_plan', { target });
      setPlans((current) => new Map(current).set(target, plan));
    } catch {
      setPlans((current) => {
        const next = new Map(current);
        next.delete(target);
        return next;
      });
    } finally {
      setScanning((current) => {
        const next = new Set(current);
        next.delete(target);
        return next;
      });
    }
  }, []);

  const scanAll = useCallback(() => {
    // Previews run on worker threads, so all categories measure at once.
    CLEAN_TARGETS.forEach((target) => void scanOne(target.id));
  }, [scanOne]);

  // The button starts over; after a clean the result stays on screen.
  const rescan = () => {
    setLastReports(null);
    scanAll();
  };

  // An undo brings files back, so what was cleaned is no longer true.
  const undone = useUndoCount((counts) => counts.quarantineRestore);
  useEffect(() => {
    setLastReports(null);
    scanAll();
  }, [scanAll, undone]);

  useEffect(() => {
    invoke<boolean>('app_is_elevated').then(setElevated).catch(() => setElevated(false));
  }, []);

  const usable = (target: CleanTarget) => {
    const info = CLEAN_TARGETS.find((item) => item.id === target);
    const plan = plans.get(target);
    return Boolean(info && plan && plan.totalBytes > 0 && (!info.admin || elevated));
  };

  const chosen = [...selected].filter(usable);
  const chosenBytes = chosen.reduce((sum, target) => sum + (plans.get(target)?.totalBytes ?? 0), 0);
  const foundBytes = [...plans.values()].reduce((sum, plan) => sum + plan.totalBytes, 0);
  const busyScanning = scanning.size > 0;

  const toggle = (target: CleanTarget) =>
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(target)) next.delete(target);
      else next.add(target);
      return next;
    });

  const clean = async () => {
    setCleaning(true);
    const reports: CleanReport[] = [];
    // One job per category: each gets its own progress toast and Undo.
    for (const target of chosen) {
      const plan = plans.get(target);
      if (!plan) continue;
      try {
        reports.push(await invoke<CleanReport>('clean_execute', { planId: plan.planId }));
      } catch (err) {
        notify('high', `Could not clean ${CLEAN_TARGETS.find((item) => item.id === target)?.label}`, messageOf(err));
      }
    }
    setCleaning(false);
    setReviewing(false);
    setLastReports(reports.length > 0 ? reports : null);
    scanAll();
    void refreshJunk();
  };

  const restorable = lastReports?.some((report) => report.receipts.some((receipt) => receipt.status.status === 'quarantined')) ?? false;
  const freed = lastReports?.reduce((sum, report) => sum + report.freedBytes, 0) ?? 0;

  return (
    <div className="flex flex-col gap-4">
      <GlassCard liquid className="overflow-hidden">
        <div className="pointer-events-none absolute -right-10 -top-24 h-64 w-64 rounded-full opacity-50 blur-3xl" style={{ background: 'rgb(var(--accent-rgb) / 0.35)' }} aria-hidden />
        <div className="relative flex flex-wrap items-center gap-6">
          <div className="min-w-0 flex-1">
            <p className="label-caps">{busyScanning ? 'Scanning…' : 'Found'}</p>
            <p className="tabular mt-1 font-display text-[40px] font-bold leading-none tracking-tight text-text">
              <AnimatedNumber value={foundBytes} format={(value) => formatBytes(value)} />
            </p>
            <p className="mt-2 text-[12.5px] text-muted">
              {chosen.length} of {CLEAN_TARGETS.length} categories selected ·{' '}
              <span className="font-semibold text-text">{formatBytes(chosenBytes)}</span> will be cleaned. Files are quarantined for 30 days first.
            </p>
          </div>
          <div className="flex flex-wrap gap-2">
            <Button variant="ghost" icon={RefreshCw} loading={busyScanning} onClick={rescan}>
              Rescan
            </Button>
            <Button variant="primary" size="lg" icon={Sparkles} disabled={chosen.length === 0 || busyScanning} onClick={() => setReviewing(true)}>
              Clean {formatBytes(chosenBytes)}
            </Button>
          </div>
        </div>
        {lastReports && (
          <motion.p initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} className="callout callout-good relative mt-4 flex items-center gap-2 text-[12.5px] text-text">
            <Check size={14} className="text-good" aria-hidden />
            Cleaned {formatBytes(freed)}.
            {restorable && (
              <>
                Changed your mind?
                <button type="button" className="font-semibold text-accent underline-offset-2 hover:underline" onClick={() => navigate('quarantine')}>
                  Restore from quarantine
                </button>
              </>
            )}
          </motion.p>
        )}
        {lastReports?.some((report) => failedCount(report) > 0) && (
          <p className="relative mt-2 text-[11.5px] text-muted">Some files were in use or protected and stayed where they are. The next clean tries them again.</p>
        )}
      </GlassCard>

      {!STORE && !elevated && (
        <p className="callout callout-warn flex items-center gap-2 text-[12.5px] text-text">
          <ShieldAlert size={14} className="text-warn" aria-hidden />
          Categories marked with a shield need administrator rights. Use the Standard badge in the title bar to restart as administrator.
        </p>
      )}

      <motion.div variants={staggerChildren} initial="hidden" animate="show" className="grid grid-cols-1 gap-3.5 md:grid-cols-2 xl:grid-cols-12">
        {CLEAN_GROUPS.map((group) => {
          const Icon = GROUP_ICON[group.id];
          const targets = CLEAN_TARGETS.filter((target) => target.group === group.id);
          const groupBytes = targets.reduce((sum, target) => sum + (plans.get(target.id)?.totalBytes ?? 0), 0);
          const picked = targets.filter((target) => chosen.includes(target.id)).length;
          return (
            <GlassCard key={group.id} padded={false} aria-label={group.label} className={cn('relative overflow-hidden', GROUP_SPAN[group.id])}>
              <Icon size={132} strokeWidth={1.1} className="pointer-events-none absolute -bottom-8 -right-8 text-text opacity-[0.05]" aria-hidden />
              <header className="relative flex items-start gap-3 px-4 pt-4">
                <span className="grid h-9 w-9 shrink-0 place-items-center rounded-[12px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.12)' }}>
                  <Icon size={17} aria-hidden />
                </span>
                <div className="min-w-0 flex-1">
                  <h2 className="font-display text-[15px] font-semibold leading-tight tracking-tight text-text">{group.label}</h2>
                  <p className="mt-0.5 text-[11.5px] leading-snug text-muted">{group.description}</p>
                </div>
              </header>
              <div className="relative flex items-baseline justify-between gap-2 px-4 pt-3">
                <p className="tabular font-display text-[26px] font-bold leading-none tracking-tight text-text">
                  <AnimatedNumber value={groupBytes} format={(value) => formatBytes(value)} />
                </p>
                <span className="tabular text-[11.5px] text-faint">
                  {picked} of {targets.length} selected
                </span>
              </div>
              <ul className="relative mt-3 flex flex-col gap-0.5 px-2 pb-2">
                {targets.map((target) => {
                  const plan = plans.get(target.id);
                  const locked = target.admin && !elevated;
                  const empty = plan !== undefined && plan.totalBytes === 0;
                  const checked = selected.has(target.id) && !locked && !empty;
                  const running = plan?.runningApps ?? [];
                  return (
                    <li key={target.id}>
                      <label
                        title={target.description}
                        className={cn(
                          'flex items-start gap-2.5 rounded-[10px] px-2 py-2 transition-colors',
                          locked || empty ? 'cursor-default opacity-60' : 'cursor-pointer',
                          checked ? 'bg-[rgb(var(--accent-rgb)/0.1)]' : !(locked || empty) && 'hover:bg-[var(--hover)]',
                        )}
                      >
                        <input
                          type="checkbox"
                          className="mt-[3px] shrink-0"
                          checked={checked}
                          disabled={locked || empty}
                          onChange={() => toggle(target.id)}
                          aria-label={`Clean ${target.label}`}
                        />
                        <span className="min-w-0 flex-1">
                          <span className="flex items-center gap-1.5 text-[12.5px] font-semibold leading-snug text-text">
                            {target.label}
                            {target.admin && (elevated ? <ShieldCheck size={12} className="shrink-0 text-good" aria-label="Runs as administrator" /> : <ShieldAlert size={12} className="shrink-0 text-warn" aria-label="Needs administrator" />)}
                          </span>
                          <span className="line-clamp-2 text-[11.5px] leading-snug text-muted">{target.description}</span>
                          {running.length > 0 && (
                            <span className="mt-1 flex items-center gap-1 text-[11.5px] font-medium text-warn">
                              <AlertTriangle size={12} className="shrink-0" aria-hidden /> Close {running.join(', ')} for a full clean
                            </span>
                          )}
                        </span>
                        <span className="shrink-0 text-right">
                          {scanning.has(target.id) && !plan ? (
                            <Skeleton className="h-4 w-12" />
                          ) : (
                            <span className={cn('tabular text-[12.5px] font-bold', empty ? 'text-faint' : 'text-text')}>{plan ? formatBytes(plan.totalBytes) : '–'}</span>
                          )}
                          {plan && plan.files.length > 0 && <span className="tabular block text-[10.5px] text-faint">{plan.files.length.toLocaleString(locale())} files</span>}
                        </span>
                      </label>
                    </li>
                  );
                })}
              </ul>
            </GlassCard>
          );
        })}
        <GlassCard padded={false} aria-label="Quarantine" className="relative overflow-hidden xl:col-span-6">
          <ArchiveRestore size={132} strokeWidth={1.1} className="pointer-events-none absolute -bottom-8 -right-8 text-text opacity-[0.05]" aria-hidden />
          <div className="relative flex h-full flex-col gap-3 p-4">
            <header className="flex items-start gap-3">
              <span className="grid h-9 w-9 shrink-0 place-items-center rounded-[12px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.12)' }}>
                <ArchiveRestore size={17} aria-hidden />
              </span>
              <div className="min-w-0 flex-1">
                <h2 className="font-display text-[15px] font-semibold leading-tight tracking-tight text-text">Quarantine</h2>
                <p className="mt-0.5 text-[11.5px] leading-snug text-muted">Cleaned files wait here for 30 days before they're deleted. Restore anything you miss, one file or a whole clean.</p>
              </div>
            </header>
            <Button variant="secondary" icon={ArchiveRestore} className="mt-auto self-start" onClick={() => navigate('quarantine')}>
              Open quarantine
            </Button>
          </div>
        </GlassCard>
      </motion.div>

      <Dialog
        open={reviewing}
        onClose={() => setReviewing(false)}
        busy={cleaning}
        width="md"
        title={`Clean ${formatBytes(chosenBytes)}?`}
        description="Files move to quarantine first, so you can restore anything for 30 days. Files modified in the last hour and files in use are skipped."
        footer={
          <>
            <Button variant="ghost" onClick={() => setReviewing(false)} disabled={cleaning}>
              Cancel
            </Button>
            <Button variant="primary" icon={Trash2} loading={cleaning} onClick={() => void clean()}>
              Clean now
            </Button>
          </>
        }
      >
        <ul className="flex flex-col divide-y divide-[var(--border)] text-[12.5px]">
          {chosen.map((target) => {
            const info = CLEAN_TARGETS.find((item) => item.id === target);
            const plan = plans.get(target);
            return (
              <li key={target} className="flex items-center justify-between gap-3 py-2">
                <span className="text-text">
                  {info?.label}
                  {target === 'recycleBin' && <span className="ml-2 text-[11px] font-semibold text-bad">not restorable</span>}
                </span>
                <span className="tabular font-semibold text-text">{formatBytes(plan?.totalBytes ?? 0)}</span>
              </li>
            );
          })}
        </ul>
      </Dialog>
    </div>
  );
}
