import { Cpu, Gauge, MemoryStick, Network } from 'lucide-react';
import type { ComponentType } from 'react';
import { DonutChart } from '../charts/DonutChart';
import { LineChart } from '../charts/LineChart';
import { formatBytes, formatMb, formatPercent, formatRate, formatUptime } from '../../lib/format';
import { useMetricsStore } from '../../stores/metricsStore';
import { useSettingsStore } from '../../stores/settingsStore';
import type { SystemSnapshot } from '../../types/metrics';
import { DiskPanel } from './DiskPanel';
import { MetricValue } from './MetricValue';

function KpiCard({
  label,
  primary,
  hint,
  icon: Icon,
}: {
  label: string;
  primary: React.ReactNode;
  hint?: React.ReactNode;
  icon: ComponentType<{ size?: number; className?: string }>;
}) {
  return (
    <section className="panel glass animate-rise-in p-5" aria-label={label}>
      <div className="flex items-center justify-between">
        <span className="label-caps">{label}</span>
        <Icon size={14} className="text-muted" aria-hidden />
      </div>
      <div className="mt-4 font-display text-[28px] font-light leading-none tracking-tight text-text">
        {primary}
      </div>
      {hint && <div className="mt-2 text-[11px] leading-relaxed text-muted">{hint}</div>}
    </section>
  );
}

function CpuCard({ snapshot }: { snapshot: SystemSnapshot }) {
  return (
    <KpiCard
      label="CPU"
      icon={Cpu}
      primary={formatPercent(snapshot.cpu.usagePercent)}
      hint={
        <>
          {snapshot.cpu.cores} cores · temp{' '}
          <MetricValue metric={snapshot.cpu.temperatureC} format={(v) => `${v.toFixed(0)}°C`} /> · power{' '}
          <MetricValue metric={snapshot.cpu.packageWatts} format={(v) => `${v.toFixed(0)} W`} />
        </>
      }
    />
  );
}

function MemoryCard({ snapshot }: { snapshot: SystemSnapshot }) {
  return (
    <KpiCard
      label="Memory"
      icon={MemoryStick}
      primary={formatPercent(snapshot.memory.usagePercent)}
      hint={`${formatMb(snapshot.memory.usedMb)} of ${formatMb(snapshot.memory.totalMb)}`}
    />
  );
}

function GpuCard({ snapshot }: { snapshot: SystemSnapshot }) {
  return (
    <KpiCard
      label="GPU"
      icon={Gauge}
      primary={<MetricValue metric={snapshot.gpu.usagePercent} format={(v) => formatPercent(v)} />}
      hint={
        <>
          {snapshot.gpu.name} · temp <MetricValue metric={snapshot.gpu.temperatureC} format={(v) => `${v.toFixed(0)}°C`} /> ·
          power <MetricValue metric={snapshot.gpu.powerWatts} format={(v) => `${v.toFixed(0)} W`} />
        </>
      }
    />
  );
}

function NetworkCard({ snapshot, unit }: { snapshot: SystemSnapshot; unit: 'bytes' | 'bits' }) {
  return (
    <KpiCard
      label="Network"
      icon={Network}
      primary={
        <span className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
          <span className="whitespace-nowrap">
            {formatRate(snapshot.network.rxBytesPerSec, unit)}{' '}
            <span className="text-muted">↓</span>
          </span>
          <span className="whitespace-nowrap text-lg text-muted">
            {formatRate(snapshot.network.txBytesPerSec, unit)} <span>↑</span>
          </span>
        </span>
      }
      hint={
        <>
          {snapshot.network.interfaceName} · up {formatUptime(snapshot.uptimeSeconds)}
        </>
      }
    />
  );
}

function PanelHeading({ title, aside }: { title: string; aside?: React.ReactNode }) {
  return (
    <div className="mb-4 flex items-center justify-between">
      <h2 className="marker text-[11px] font-medium uppercase tracking-[0.12em] text-muted">{title}</h2>
      {aside && <span className="label-caps">{aside}</span>}
    </div>
  );
}

function PerformancePanel() {
  const cpu = useMetricsStore((s) => s.cpuHistory);
  const ram = useMetricsStore((s) => s.ramHistory);
  return (
    <section className="panel glass p-5" aria-label="CPU and memory history">
      <PanelHeading title="CPU & memory" aside="live" />
      <div className="h-32">
        <LineChart
          ariaLabel="CPU and memory usage over the last few minutes"
          formatValue={(value) => `${value.toFixed(0)}%`}
          series={[
            { values: cpu, color: 'var(--accent)', label: 'CPU' },
            { values: ram, color: 'var(--good)', label: 'Memory' },
          ]}
        />
      </div>
      <div className="mt-3 flex gap-4 border-t border-border pt-3 text-[11px] text-muted">
        <Legend color="var(--accent)" label="CPU" />
        <Legend color="var(--good)" label="Memory" />
      </div>
    </section>
  );
}

function NetworkPanel({ unit }: { unit: 'bytes' | 'bits' }) {
  const rx = useMetricsStore((s) => s.rxHistory);
  const tx = useMetricsStore((s) => s.txHistory);
  const max = Math.max(1024, ...rx, ...tx);
  return (
    <section className="panel glass p-5" aria-label="Network throughput">
      <PanelHeading title="Network throughput" />
      <div className="h-24">
        <LineChart
          ariaLabel="Network receive and transmit speed"
          max={max}
          formatValue={(value) => formatRate(value, unit)}
          series={[
            { values: rx, color: 'var(--accent)', label: 'Down' },
            { values: tx, color: 'var(--warn)', label: 'Up' },
          ]}
        />
      </div>
      <div className="mt-3 flex gap-4 border-t border-border pt-3 text-[11px] text-muted">
        <Legend color="var(--accent)" label={`Download (${formatBytes(max, unit)} max)`} />
        <Legend color="var(--warn)" label="Upload" />
      </div>
    </section>
  );
}

function MemoryDonut({ snapshot }: { snapshot: SystemSnapshot }) {
  const used = snapshot.memory.usedMb;
  const total = snapshot.memory.totalMb;
  return (
    <section className="panel glass flex flex-col items-center gap-2 p-4" aria-label="Memory composition">
      <div className="w-full">
        <PanelHeading title="Memory" />
      </div>
      <DonutChart
        ariaLabel="Used and free memory"
        size={96}
        thickness={10}
        formatValue={(value) => formatMb(value)}
        slices={[
          { value: used, color: 'var(--accent)', label: 'Used' },
          { value: Math.max(total - used, 0), color: 'var(--surface-2)', label: 'Free' },
        ]}
        centerValue={formatPercent(snapshot.memory.usagePercent)}
        centerLabel={formatMb(total)}
      />
      <p className="text-[11px] text-muted">{formatMb(used)} in use</p>
    </section>
  );
}

function Legend({ color, label }: { color: string; label: string }) {
  return (
    <span className="flex items-center gap-1.5">
      <span className="h-1.5 w-1.5 rounded-full" style={{ background: color }} aria-hidden />
      {label}
    </span>
  );
}

export function DashboardPage() {
  const latest = useMetricsStore((s) => s.latest);
  const unit = useSettingsStore((s) => s.settings?.networkUnit ?? 'bytes');

  if (!latest) {
    return (
      <div className="panel glass flex min-h-48 items-center justify-center p-8 text-center text-muted">
        Waiting for the first sample…
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <CpuCard snapshot={latest} />
        <MemoryCard snapshot={latest} />
        <GpuCard snapshot={latest} />
        <NetworkCard snapshot={latest} unit={unit} />
      </div>
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-3">
        <div className="flex flex-col gap-4 xl:col-span-2">
          <PerformancePanel />
          <NetworkPanel unit={unit} />
        </div>
        <div className="flex flex-col gap-4">
          <MemoryDonut snapshot={latest} />
          <DiskPanel />
        </div>
      </div>
    </div>
  );
}
