import { Activity } from 'lucide-react';
import { formatBytes, formatMb, formatPercent, formatRate, formatUptime } from '../../lib/format';
import { useMetricsStore } from '../../stores/metricsStore';
import { useSettingsStore } from '../../stores/settingsStore';
import { metricValue } from '../../types/metrics';
import { LineChart } from '../charts/LineChart';
import { MetricValue } from '../dashboard/MetricValue';
import { BentoGrid } from '../ui/Bento';
import { EmptyState, ProgressBar } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { RingGauge } from '../ui/RingGauge';
import { Sparkline } from '../ui/Sparkline';

function Legend({ color, label }: { color: string; label: string }) {
  return (
    <span className="flex items-center gap-1.5">
      <span className="h-2 w-2 rounded-full" style={{ background: color }} aria-hidden />
      {label}
    </span>
  );
}

/** Live CPU, memory, GPU and network detail with ~5 minutes of history. */
export function PerformancePage() {
  const latest = useMetricsStore((s) => s.latest);
  const cpu = useMetricsStore((s) => s.cpuHistory);
  const ram = useMetricsStore((s) => s.ramHistory);
  const rx = useMetricsStore((s) => s.rxHistory);
  const tx = useMetricsStore((s) => s.txHistory);
  const diskRead = useMetricsStore((s) => s.diskReadHistory);
  const diskWrite = useMetricsStore((s) => s.diskWriteHistory);
  const unit = useSettingsStore((s) => s.settings?.networkUnit ?? 'bytes');

  if (!latest) {
    return (
      <GlassCard>
        <EmptyState icon={Activity} title="Waiting for the first sample…" description="Live metrics start a second after the app opens." />
      </GlassCard>
    );
  }

  const netMax = Math.max(1024, ...rx, ...tx);
  const gpuUsage = metricValue(latest.gpu.usagePercent);
  const vramUsed = metricValue(latest.gpu.memoryUsedMb);
  const vramTotal = metricValue(latest.gpu.memoryTotalMb);

  return (
    <BentoGrid>
      <GlassCard span={3} eyebrow="Processor" title={latest.cpu.name} subtitle={`${latest.cpu.cores} logical cores`}>
        <div className="mt-auto flex items-end justify-between gap-3">
          <RingGauge value={latest.cpu.usagePercent} label="CPU usage" />
          <dl className="text-right text-[12px] text-muted">
            <dt className="sr-only">Temperature</dt>
            <dd>
              Temp <MetricValue metric={latest.cpu.temperatureC} format={(v) => `${v.toFixed(0)}°C`} />
            </dd>
            <dt className="sr-only">Power</dt>
            <dd>
              Power <MetricValue metric={latest.cpu.packageWatts} format={(v) => `${v.toFixed(0)} W`} />
            </dd>
          </dl>
        </div>
      </GlassCard>
      <GlassCard span={3} eyebrow="Memory" title={formatMb(latest.memory.totalMb)} subtitle={`${formatMb(latest.memory.usedMb)} in use`}>
        <div className="mt-auto flex items-end justify-between gap-3">
          <RingGauge value={latest.memory.usagePercent} label="Memory usage" />
          <p className="text-right text-[12px] text-muted">
            Swap {formatMb(latest.memory.swapUsedMb)}
            <br />
            of {formatMb(latest.memory.swapTotalMb)}
          </p>
        </div>
      </GlassCard>
      <GlassCard span={3} eyebrow="Graphics" title={latest.gpu.name} subtitle={vramTotal !== undefined ? `${formatMb(vramTotal)} VRAM` : 'VRAM unavailable'}>
        <div className="mt-auto flex items-end justify-between gap-3">
          <RingGauge value={gpuUsage ?? null} label="GPU usage" />
          <dl className="text-right text-[12px] text-muted">
            <dd>
              Temp <MetricValue metric={latest.gpu.temperatureC} format={(v) => `${v.toFixed(0)}°C`} />
            </dd>
            <dd>
              Power <MetricValue metric={latest.gpu.powerWatts} format={(v) => `${v.toFixed(0)} W`} />
            </dd>
          </dl>
        </div>
        {vramUsed !== undefined && vramTotal !== undefined && vramTotal > 0 && (
          <ProgressBar className="mt-3" value={(vramUsed / vramTotal) * 100} label="VRAM usage" />
        )}
      </GlassCard>
      <GlassCard span={3} eyebrow="Network" title={latest.network.interfaceName} subtitle={`Up for ${formatUptime(latest.uptimeSeconds)}`}>
        <div className="mt-auto flex flex-col gap-1 text-[13px]">
          <span className="tabular font-display text-[22px] font-semibold tracking-tight text-text">
            ↓ {formatRate(latest.network.rxBytesPerSec, unit)}
          </span>
          <span className="tabular text-muted">↑ {formatRate(latest.network.txBytesPerSec, unit)}</span>
        </div>
      </GlassCard>

      <GlassCard span={6} rows={2} eyebrow="Per core" title={`${latest.cpu.perCore?.length ?? latest.cpu.cores} logical processors`}>
        <div className="grid grid-cols-8 gap-1.5" role="list" aria-label="Per-core CPU usage">
          {(latest.cpu.perCore ?? []).map((usage, index) => (
            <div key={index} role="listitem" aria-label={`Core ${index}: ${Math.round(usage)}%`} className="relative h-9 overflow-hidden rounded-[8px]" style={{ background: 'var(--track)' }} title={`Core ${index}: ${Math.round(usage)}%`}>
              <span className="absolute inset-x-0 bottom-0 transition-[height] duration-500" style={{ height: `${Math.max(4, usage)}%`, background: 'linear-gradient(180deg, rgb(var(--accent-rgb) / 0.95), rgb(var(--accent-rgb) / 0.55))' }} />
              <span className="tabular absolute inset-x-0 top-0.5 text-center text-[9.5px] font-semibold text-text">{Math.round(usage)}</span>
            </div>
          ))}
          {(latest.cpu.perCore ?? []).length === 0 && <p className="col-span-8 text-[12px] text-muted">Per-core data appears after the next sample.</p>}
        </div>
      </GlassCard>
      <GlassCard
        span={6}
        rows={2}
        eyebrow="Disk activity"
        title={`${formatRate(latest.disk?.readBytesPerSec ?? 0, 'bytes')} read`}
        subtitle={`${formatRate(latest.disk?.writeBytesPerSec ?? 0, 'bytes')} written`}
      >
        <div className="relative mt-auto">
          <Sparkline values={diskRead.slice(-90)} max={Math.max(1024, ...diskRead.slice(-90), ...diskWrite.slice(-90))} height={56} label="Disk read speed" />
          <div className="absolute inset-0 opacity-70">
            <Sparkline values={diskWrite.slice(-90)} max={Math.max(1024, ...diskRead.slice(-90), ...diskWrite.slice(-90))} height={56} color="var(--warn)" label="Disk write speed" />
          </div>
        </div>
      </GlassCard>

      <GlassCard span={8} rows={3} eyebrow="Live" title="CPU & memory" subtitle="Last 5 minutes">
        <div className="min-h-40 flex-1">
          <LineChart
            ariaLabel="CPU and memory usage over the last few minutes"
            formatValue={(value) => formatPercent(value)}
            series={[
              { values: cpu, color: 'var(--accent)', label: 'CPU' },
              { values: ram, color: 'var(--good)', label: 'Memory' },
            ]}
          />
        </div>
        <div className="mt-3 flex gap-4 text-[12px] text-muted">
          <Legend color="var(--accent)" label="CPU" />
          <Legend color="var(--good)" label="Memory" />
        </div>
      </GlassCard>
      <GlassCard span={4} rows={3} eyebrow="Live" title="Network" subtitle={`Peak ${formatBytes(netMax, unit)}/s`}>
        <div className="min-h-40 flex-1">
          <LineChart
            ariaLabel="Network receive and transmit speed"
            max={netMax}
            formatValue={(value) => formatRate(value, unit)}
            series={[
              { values: rx, color: 'var(--accent)', label: 'Down' },
              { values: tx, color: 'var(--warn)', label: 'Up' },
            ]}
          />
        </div>
        <div className="mt-3 flex gap-4 text-[12px] text-muted">
          <Legend color="var(--accent)" label="Download" />
          <Legend color="var(--warn)" label="Upload" />
        </div>
      </GlassCard>
    </BentoGrid>
  );
}
