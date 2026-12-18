import { useMemo } from 'react';
import { totalJunk, useInsights } from '../stores/insightsStore';
import { useMetricsStore } from '../stores/metricsStore';
import { computeHealth } from './health';
import type { HealthReport } from './health';

/** Live health report from shared insights + the latest metrics sample. */
export function useHealth(): HealthReport {
  const disks = useInsights((s) => s.disks);
  const junk = useInsights((s) => s.junk);
  const startup = useInsights((s) => s.startup);
  const update = useInsights((s) => s.update);
  // Round so the score doesn't flicker with every 1 s sample.
  const cpu = useMetricsStore((s) => (s.latest ? Math.round(s.latest.cpu.usagePercent / 5) * 5 : undefined));
  const ram = useMetricsStore((s) => (s.latest ? Math.round(s.latest.memory.usagePercent) : undefined));
  return useMemo(
    () =>
      computeHealth({
        cpuPercent: cpu,
        ramPercent: ram,
        disks,
        junkBytes: totalJunk(junk),
        startupEnabled: startup?.filter((entry) => entry.enabled).length ?? null,
        updateAvailable: update?.available != null,
      }),
    [cpu, ram, disks, junk, startup, update],
  );
}
