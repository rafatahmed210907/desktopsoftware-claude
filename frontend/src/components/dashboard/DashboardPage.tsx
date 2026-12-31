import { ArrowRight, Gauge, HardDrive, MemoryStick, RefreshCw, Rocket, Sparkles, Trash2, Zap } from 'lucide-react';
import { useEffect } from 'react';
import type { ComponentType } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { formatBytes, formatMb, formatRate } from '../../lib/format';
import { formatSpan } from '../../lib/time';
import { GRADE_LABEL, GRADE_TONE } from '../../lib/health';
import { useHealth } from '../../lib/useHealth';
import { JUNK_TARGETS, totalJunk, useInsights } from '../../stores/insightsStore';
import { useMetricsInterval, useMetricsStore } from '../../stores/metricsStore';
import { notify } from '../../stores/notificationStore';
import { saveSettings, useSettingsStore } from '../../stores/settingsStore';
import { useUiStore } from '../../stores/uiStore';
import { CLEAN_TARGETS } from '../../types/maintenance';
import { metricValue } from '../../types/metrics';
import type { ViewId } from '../../types/models';
import { AnimatedNumber } from '../ui/AnimatedNumber';
import { BentoGrid } from '../ui/Bento';
import { Button } from '../ui/Button';
import { ProgressBar, Skeleton, StatusDot } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { RingGauge } from '../ui/RingGauge';
import { SegmentedControl } from '../ui/SegmentedControl';
import { Sparkline } from '../ui/Sparkline';
import { Switch } from '../ui/Switch';
import { toneForPercent } from '../ui/tone';
import { isHere } from '../app-shell/routes';

type Icon = ComponentType<{ size?: number; className?: string; 'aria-hidden'?: boolean }>;

function TileIcon({ icon: Icon }: { icon: Icon }) {
  return (
    <span className="grid h-8 w-8 place-items-center rounded-xl text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.12)' }}>
      <Icon size={16} aria-hidden />
    </span>
  );
}

function OpenLink({ view, label }: { view: ViewId; label: string }) {
  const navigate = useUiStore((s) => s.navigate);
  return (
    <button type="button" onClick={() => navigate(view)} aria-label={label} className="icon-btn h-7 w-7">
      <ArrowRight size={15} aria-hidden />
    </button>
  );
}

function greeting(now = new Date()): string {
  const hour = now.getHours();
  if (hour < 5) return 'Working late';
  if (hour < 12) return 'Good morning';
  if (hour < 18) return 'Good afternoon';
  return 'Good evening';
}

/** Fits plan names in a segmented control: "High performance" -> "Performance". */
function shortPlanName(name: string): string {
  const clean = name.replace(/ \(.*\)$/, '');
  const known: Record<string, string> = {
    'high performance': 'Performance',
    'ultimate performance': 'Ultimate',
    'power saver': 'Saver',
  };
  return known[clean.toLowerCase()] ?? (clean.length > 14 ? `${clean.slice(0, 13)}…` : clean);
}

// -- Hero ------------------------------------------------------------------

function HealthHero() {
  const health = useHealth();
  const loaded = useInsights((s) => s.loadedAtMs !== null);
  const loading = useInsights((s) => s.loading);
  const refresh = useInsights((s) => s.refresh);
  const navigate = useUiStore((s) => s.navigate);
  const top = health.issues[0];

  return (
    <GlassCard span={6} rows={3} liquid className="overflow-hidden" aria-label="PC health">
      <div className="pointer-events-none absolute -right-16 -top-20 h-64 w-64 rounded-full opacity-60 blur-3xl" style={{ background: 'rgb(var(--accent-rgb) / 0.35)' }} aria-hidden />
      <div className="relative flex h-full flex-col">
        <p className="label-caps">{greeting()}</p>
        <div className="mt-3 flex items-center gap-5">
          <RingGauge value={loaded ? health.score : null} size={124} stroke={11} tone={GRADE_TONE[health.grade]} label="PC health score">
            <div className="flex flex-col items-center">
              <span className="tabular font-display text-[34px] font-bold leading-none tracking-tight text-text">
                {loaded ? <AnimatedNumber value={health.score} /> : '–'}
              </span>
              <span className="mt-1 text-[10.5px] font-medium uppercase tracking-wider text-faint">of 100</span>
            </div>
          </RingGauge>
          <div className="min-w-0">
            <h2 className="font-display text-[26px] font-semibold leading-tight tracking-tight text-text">
              {loaded ? GRADE_LABEL[health.grade] : 'Checking your PC…'}
            </h2>
            <p className="mt-1 text-[13px] text-muted">
              {!loaded
                ? 'Measuring disks, junk files and startup apps.'
                : health.issues.length === 0
                  ? 'Nothing needs your attention right now.'
                  : `${health.issues.length} thing${health.issues.length === 1 ? '' : 's'} worth a look.`}
            </p>
          </div>
        </div>

        <ul className="mt-4 flex flex-col gap-1">
          {health.issues.slice(0, 3).map((issue) => (
            <li key={issue.id}>
              <button
                type="button"
                onClick={() => navigate(issue.view)}
                className="flex w-full items-center gap-3 rounded-xl px-2.5 py-2 text-left transition-colors hover:bg-[var(--hover)]"
              >
                <StatusDot tone={issue.tone} />
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-[13px] font-medium text-text">{issue.label}</span>
                  <span className="block truncate text-[11.5px] text-muted">{issue.detail}</span>
                </span>
                <ArrowRight size={14} className="text-faint" aria-hidden />
              </button>
            </li>
          ))}
        </ul>

        <div className="mt-auto flex flex-wrap items-center gap-2 pt-4">
          {top ? (
            <Button variant="primary" icon={Sparkles} onClick={() => navigate(top.view)}>
              Fix: {top.label}
            </Button>
          ) : (
            <Button variant="primary" icon={Gauge} onClick={() => navigate('performance')}>
              Open performance
            </Button>
          )}
          <Button variant="ghost" icon={RefreshCw} loading={loading} onClick={() => void refresh()}>
            Re-check
          </Button>
        </div>
      </div>
    </GlassCard>
  );
}

// -- Live tiles ------------------------------------------------------------

function CpuTile() {
  const latest = useMetricsStore((s) => s.latest);
  const history = useMetricsStore((s) => s.cpuHistory);
  const interval = useMetricsInterval();
  return (
    <GlassCard span={3} rows={3} eyebrow="Processor" title={latest?.cpu.name ?? 'CPU'} actions={<OpenLink view="performance" label="Open performance" />}>
      {latest ? (
        <>
          <div className="flex items-center justify-between">
            <RingGauge value={latest.cpu.usagePercent} label="CPU usage" />
            <div className="text-right">
              <StatusDot tone={toneForPercent(latest.cpu.usagePercent) === 'accent' ? 'good' : toneForPercent(latest.cpu.usagePercent)}>
                {latest.cpu.usagePercent > 90 ? 'Busy' : 'Optimal'}
              </StatusDot>
              <p className="mt-1 text-[11.5px] text-muted">{latest.cpu.cores} threads</p>
            </div>
          </div>
          <div className="mt-auto pt-3">
            <Sparkline values={history.slice(-60)} max={100} height={48} label={`CPU usage, last ${formatSpan(60 * interval)}`} />
          </div>
        </>
      ) : (
        <p className="text-[13px] text-muted">Waiting for the first sample…</p>
      )}
    </GlassCard>
  );
}

function GpuTile() {
  const latest = useMetricsStore((s) => s.latest);
  const usage = latest ? metricValue(latest.gpu.usagePercent) : undefined;
  const temp = latest ? metricValue(latest.gpu.temperatureC) : undefined;
  return (
    <GlassCard span={3} rows={3} eyebrow="Graphics" title={latest?.gpu.name ?? 'GPU'} actions={<OpenLink view="performance" label="Open performance" />}>
      {latest ? (
        <div className="flex h-full flex-col">
          <div className="flex items-center justify-between">
            <RingGauge value={temp ?? null} label="GPU temperature" tone={temp === undefined ? 'accent' : temp > 85 ? 'bad' : temp > 75 ? 'warn' : 'accent'}>
              <div className="flex flex-col items-center">
                <span className="tabular font-display text-[19px] font-semibold text-text">{temp === undefined ? '–' : `${Math.round(temp)}°`}</span>
                <span className="text-[10px] text-faint">Temp</span>
              </div>
            </RingGauge>
            <StatusDot tone={usage === undefined ? 'warn' : 'good'}>{usage === undefined ? 'No sensor' : 'Optimal'}</StatusDot>
          </div>
          <div className="mt-auto pt-3">
            <div className="mb-1.5 flex justify-between text-[11.5px] text-muted">
              <span>Utilization</span>
              <span className="tabular font-semibold text-text">{usage === undefined ? '–' : `${Math.round(usage)}%`}</span>
            </div>
            <ProgressBar value={usage ?? 0} label="GPU utilization" />
          </div>
        </div>
      ) : (
        <p className="text-[13px] text-muted">Waiting for the first sample…</p>
      )}
    </GlassCard>
  );
}

function MemoryTile() {
  const memory = useMetricsStore((s) => s.latest?.memory);
  return (
    <GlassCard span={3} rows={2} eyebrow="Memory" title={memory ? formatMb(memory.totalMb) : 'RAM'} actions={<TileIcon icon={MemoryStick} />}>
      <div className="mt-auto">
        <div className="mb-1.5 flex justify-between text-[11.5px] text-muted">
          <span>{memory ? `${formatMb(memory.usedMb)} used` : 'Usage'}</span>
          <span className="tabular font-semibold text-text">{memory ? `${Math.round(memory.usagePercent)}%` : '–'}</span>
        </div>
        <ProgressBar value={memory?.usagePercent ?? null} label="Memory usage" />
      </div>
    </GlassCard>
  );
}

function StorageTile() {
  const disks = useInsights((s) => s.disks);
  const system = disks?.find((disk) => disk.mount.toUpperCase().startsWith('C')) ?? disks?.[0];
  const used = system && system.totalBytes > 0 ? (system.usedBytes / system.totalBytes) * 100 : null;
  return (
    <GlassCard
      span={3}
      rows={2}
      eyebrow="Storage"
      title={system ? `${system.mount} ${system.kind === 'unknown' ? '' : system.kind.toUpperCase()}`.trim() : 'Drives'}
      actions={<OpenLink view="disks" label="Open disks" />}
    >
      <div className="mt-auto">
        {system ? (
          <>
            <div className="mb-1.5 flex justify-between text-[11.5px] text-muted">
              <span>{formatBytes(system.freeBytes)} free</span>
              <span className="tabular font-semibold text-text">{used === null ? '–' : `${Math.round(used)}%`}</span>
            </div>
            <ProgressBar value={used} label={`${system.mount} used space`} />
            {disks && disks.length > 1 && <p className="mt-1.5 text-[11px] text-faint">{`+${disks.length - 1} more`}</p>}
          </>
        ) : disks === null ? (
          <Skeleton className="h-6 w-full" />
        ) : (
          <p className="text-[12px] text-muted">No drives reported.</p>
        )}
      </div>
    </GlassCard>
  );
}

function NetworkTile() {
  const latest = useMetricsStore((s) => s.latest);
  const rx = useMetricsStore((s) => s.rxHistory);
  const tx = useMetricsStore((s) => s.txHistory);
  const unit = useSettingsStore((s) => s.settings?.networkUnit ?? 'bytes');
  const span = formatSpan(90 * useMetricsInterval());
  const recentRx = rx.slice(-90);
  const recentTx = tx.slice(-90);
  const max = Math.max(1024, ...recentRx, ...recentTx);
  return (
    <GlassCard
      span={6}
      rows={2}
      eyebrow="Network"
      title={latest?.network.interfaceName ?? 'Network'}
      actions={
        latest && (
          <div className="flex gap-3 text-[12px] font-semibold tabular">
            <span className="text-accent">↓ {formatRate(latest.network.rxBytesPerSec, unit)}</span>
            <span className="text-muted">↑ {formatRate(latest.network.txBytesPerSec, unit)}</span>
          </div>
        )
      }
    >
      <div className="relative mt-auto">
        <Sparkline values={recentRx} max={max} height={64} label={`Download speed, last ${span}`} />
        <div className="absolute inset-0 opacity-60">
          <Sparkline values={recentTx} max={max} height={64} color="var(--muted)" label={`Upload speed, last ${span}`} />
        </div>
      </div>
    </GlassCard>
  );
}

// -- Action tiles -----------------------------------------------------------

function QuickCleanTile() {
  const junk = useInsights((s) => s.junk);
  const total = totalJunk(junk);
  const navigate = useUiStore((s) => s.navigate);
  return (
    <GlassCard span={isHere('startup') ? 4 : 6} rows={3} eyebrow="Quick clean" title={total === null ? 'Measuring junk…' : `${formatBytes(total)} reclaimable`} actions={<TileIcon icon={Trash2} />}>
      <ul className="flex flex-col gap-1.5 text-[12.5px]">
        {(junk ? [...junk].sort((a, b) => b.bytes - a.bytes).map((item) => item.target) : JUNK_TARGETS).slice(0, 5).map((target) => {
          const entry = junk?.find((item) => item.target === target);
          const label = CLEAN_TARGETS.find((item) => item.id === target)?.label ?? target;
          return (
            <li key={target} className="flex items-center justify-between gap-2">
              <span className="text-muted">{label}</span>
              {entry ? <span className="tabular font-medium text-text">{formatBytes(entry.bytes)}</span> : <Skeleton className="h-3 w-12" />}
            </li>
          );
        })}
      </ul>
      <div className="mt-auto pt-4">
        <Button variant="primary" size="sm" icon={Trash2} onClick={() => navigate('cleaner')} disabled={total === 0}>
          Review & clean
        </Button>
      </div>
    </GlassCard>
  );
}

function StartupTile() {
  const startup = useInsights((s) => s.startup);
  const navigate = useUiStore((s) => s.navigate);
  const enabled = startup?.filter((entry) => entry.enabled) ?? [];
  return (
    <GlassCard
      span={4}
      rows={3}
      eyebrow="Startup impact"
      title={startup === null ? 'Reading startup…' : `${enabled.length} of ${startup.length} launch at sign-in`}
      actions={<TileIcon icon={Rocket} />}
    >
      <ul className="flex flex-col gap-1.5">
        {enabled.slice(0, 4).map((entry) => (
          <li key={entry.id} className="flex items-center gap-2 text-[12.5px]">
            <StatusDot tone="good" />
            <span className="truncate text-text">{entry.name}</span>
          </li>
        ))}
        {startup !== null && enabled.length === 0 && <li className="text-[12.5px] text-muted">Nothing launches with Windows. Fast boots ahead.</li>}
        {startup === null && <Skeleton className="h-16 w-full" />}
      </ul>
      <div className="mt-auto pt-4">
        <Button size="sm" variant="secondary" trailingIcon={ArrowRight} onClick={() => navigate('startup')}>
          Manage startup
        </Button>
      </div>
    </GlassCard>
  );
}

function DebloatTile() {
  const applied = useInsights((s) => s.debloatApplied);
  const total = useInsights((s) => s.debloatTotal);
  const navigate = useUiStore((s) => s.navigate);
  const count = applied?.length ?? 0;
  const percent = total ? (count / total) * 100 : null;
  return (
    <GlassCard span={4} rows={3} eyebrow="Debloat" title={applied === null ? 'Checking tweaks…' : `${count} tweak${count === 1 ? '' : 's'} active`} actions={<TileIcon icon={Sparkles} />}>
      <p className="text-[12.5px] text-muted">
        {total ? `${total} reversible tweaks available: telemetry, ads, Copilot, widgets and more.` : 'Privacy and bloat tweaks, each reversible.'}
      </p>
      <div className="mt-3">
        <ProgressBar value={percent} tone="accent" label="Share of debloat tweaks applied" />
      </div>
      <div className="mt-auto pt-4">
        <Button size="sm" variant="secondary" trailingIcon={ArrowRight} onClick={() => navigate('debloat')}>
          {count > 0 ? 'Review tweaks' : 'Start debloating'}
        </Button>
      </div>
    </GlassCard>
  );
}

function QuickTogglesTile() {
  const plans = useInsights((s) => s.powerPlans);
  const refreshPower = useInsights((s) => s.refreshPower);
  const visualMode = useInsights((s) => s.visualMode);
  const setVisualMode = useInsights((s) => s.setVisualMode);
  const settings = useSettingsStore((s) => s.settings);
  const active = plans?.find((plan) => plan.active);

  const setPlan = async (guid: string) => {
    const plan = plans?.find((item) => item.guid === guid);
    try {
      await invoke('power_plan_set', { guid });
      notify('medium', 'Power plan activated', `${plan?.name ?? 'Plan'} is now kept active.`);
    } catch (err) {
      notify('high', 'Could not change the power plan', messageOf(err));
    }
    await refreshPower();
  };

  const setEffects = async (mode: number) => {
    try {
      const state = await invoke<{ mode: number }>('visual_effects_mode', { mode });
      setVisualMode(state.mode);
    } catch (err) {
      notify('high', 'Could not change visual effects', messageOf(err));
    }
  };

  return (
    <GlassCard span={6} rows={3} eyebrow="Quick settings" title="Tune this PC" actions={<TileIcon icon={Zap} />}>
      <div className="flex flex-col divide-y divide-[var(--border)]">
        <div className="flex items-center justify-between gap-3 py-2.5">
          <div>
            <p className="text-[13px] font-medium text-text">Power plan</p>
            <p className="text-[11.5px] text-muted">{active ? active.name : 'Reading plans…'}</p>
          </div>
          {plans && plans.length > 0 && (
            <SegmentedControl
              label="Power plan"
              size="sm"
              value={active?.guid}
              onChange={(guid) => void setPlan(guid)}
              options={plans.slice(0, 3).map((plan) => ({ value: plan.guid, label: shortPlanName(plan.name) }))}
            />
          )}
        </div>
        {isHere('effects') && <div className="flex items-center justify-between gap-3 py-2.5">
          <div>
            <p className="text-[13px] font-medium text-text">Visual effects</p>
            <p className="text-[11.5px] text-muted">Windows animations and shadows</p>
          </div>
          <SegmentedControl
            label="Visual effects"
            size="sm"
            value={visualMode === 1 || visualMode === 2 || visualMode === 0 ? visualMode : undefined}
            onChange={(mode) => void setEffects(mode)}
            options={[
              { value: 1, label: 'Best look' },
              { value: 2, label: 'Fastest' },
              { value: 0, label: 'Auto' },
            ]}
          />
        </div>}
        <div className="flex items-center justify-between gap-3 py-2.5">
          <div>
            <p className="text-[13px] font-medium text-text">Start with Windows</p>
            <p className="text-[11.5px] text-muted">Open the utility when you sign in</p>
          </div>
          <Switch
            label="Start with Windows"
            checked={settings?.startWithWindows ?? false}
            onChange={() => void saveSettings({ startWithWindows: !(settings?.startWithWindows ?? false) })}
          />
        </div>
      </div>
    </GlassCard>
  );
}

function DrivesTile() {
  const disks = useInsights((s) => s.disks);
  return (
    <GlassCard span={isHere('startup') ? 6 : 12} rows={3} eyebrow="Drive health" title={disks ? `${disks.length} drive${disks.length === 1 ? '' : 's'}` : 'Reading drives…'} actions={<OpenLink view="disks" label="Open disks" />}>
      <ul className="flex flex-col gap-3">
        {disks?.slice(0, 4).map((disk) => {
          const used = disk.totalBytes > 0 ? (disk.usedBytes / disk.totalBytes) * 100 : 0;
          const tone = disk.health.status === 'critical' ? 'bad' : disk.health.status === 'warning' ? 'warn' : disk.health.status === 'good' ? 'good' : 'accent';
          return (
            <li key={disk.id} className="flex items-center gap-3">
              <HardDrive size={16} className="shrink-0 text-muted" aria-hidden />
              <div className="min-w-0 flex-1">
                <div className="mb-1 flex items-center justify-between gap-2 text-[12.5px]">
                  <span className="truncate font-medium text-text">
                    {disk.mount} <span className="font-normal text-faint">{disk.name}</span>
                  </span>
                  <StatusDot tone={tone}>
                    {disk.health.status === 'good' ? 'Healthy' : disk.health.status === 'unknown' ? 'Unknown' : disk.health.status === 'warning' ? 'Warning' : 'Critical'}
                    {disk.smart?.healthPercent != null && <span className="tabular"> {disk.smart.healthPercent}%</span>}
                  </StatusDot>
                </div>
                <ProgressBar value={used} label={`${disk.mount} used space`} />
              </div>
            </li>
          );
        })}
        {disks === null && <Skeleton className="h-20 w-full" />}
      </ul>
    </GlassCard>
  );
}

/** Bento dashboard: health hero, live vitals, and one-click routes to fixes. */
export function DashboardPage() {
  const refresh = useInsights((s) => s.refresh);

  // Insights are shared app-wide; only load them here if nothing has yet
  // (refresh() itself ignores calls while a load is running).
  useEffect(() => {
    if (useInsights.getState().loadedAtMs === null) void refresh();
  }, [refresh]);

  return (
    <BentoGrid>
      <HealthHero />
      <CpuTile />
      <GpuTile />
      <MemoryTile />
      <StorageTile />
      <NetworkTile />
      <QuickCleanTile />
      {isHere('startup') && <StartupTile />}
      {isHere('debloat') && <DebloatTile />}
      <QuickTogglesTile />
      <DrivesTile />
    </BentoGrid>
  );
}
