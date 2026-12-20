import type { CSSProperties } from 'react';
import type { SystemSnapshot } from '../types/metrics';
import { GROUP_SHORT, selectedMetrics, type MetricGroup, type OverlayMetric } from './metrics';
import type { OverlaySettings } from './types';

const FONT_PX: Record<OverlaySettings['fontSize'], number> = { small: 12, standard: 14, large: 18 };
const COLOR: Record<OverlaySettings['fontColor'], string> = {
  white: 'var(--hud-white)',
  accent: 'var(--accent)',
  green: 'var(--hud-green)',
  cyan: 'var(--hud-cyan)',
  yellow: 'var(--hud-yellow)',
};

const value = (metric: OverlayMetric, snapshot: SystemSnapshot | null) => (snapshot ? metric.read(snapshot) : null) ?? 'N/A';

/** Metrics grouped for the linear/double layouts: "GPU 3 % 43 °C | CPU 8 %". */
function groups(metrics: OverlayMetric[]) {
  const out: { group: MetricGroup; metrics: OverlayMetric[] }[] = [];
  for (const metric of metrics) {
    const last = out[out.length - 1];
    if (last && last.group === metric.group) last.metrics.push(metric);
    else out.push({ group: metric.group, metrics: [metric] });
  }
  return out;
}

/**
 * The HUD text in the chosen layout: stacked (label / value rows), linear
 * (one line, grouped) or double (the groups over two lines). Used by the
 * real overlay and by the preview, so the preview is exact.
 */
export function OverlayReadout({ settings, snapshot, scale = 1 }: { settings: OverlaySettings; snapshot: SystemSnapshot | null; scale?: number }) {
  const metrics = selectedMetrics(settings.metrics);
  if (metrics.length === 0) return null;
  const style: CSSProperties = {
    color: COLOR[settings.fontColor],
    fontSize: FONT_PX[settings.fontSize] * scale,
    background: `rgb(0 0 0 / ${settings.opacity / 100})`,
    padding: `${6 * scale}px ${10 * scale}px`,
    borderRadius: 8 * scale,
    // Legible on bright scenes even with no background.
    textShadow: '0 1px 2px rgb(0 0 0 / 0.9), 0 0 6px rgb(0 0 0 / 0.6)',
    lineHeight: 1.35,
  };

  if (settings.layout === 'stacked') {
    return (
      <div className="hud-readout grid grid-cols-[auto_auto] gap-x-[2.2em] font-medium" style={style}>
        {metrics.map((metric) => (
          <div key={metric.id} className="contents">
            <span>{metric.short}</span>
            <span className="tabular text-right font-bold">{value(metric, snapshot)}</span>
          </div>
        ))}
      </div>
    );
  }

  const grouped = groups(metrics);
  const lines = settings.layout === 'double' && grouped.length > 1 ? [grouped.slice(0, Math.ceil(grouped.length / 2)), grouped.slice(Math.ceil(grouped.length / 2))] : [grouped];
  return (
    <div className="hud-readout flex flex-col whitespace-nowrap font-medium" style={style}>
      {lines.map((line, index) => (
        <div key={index}>
          {line.map((entry, at) => (
            <span key={entry.group}>
              {at > 0 && <span className="mx-[0.5em] opacity-60">|</span>}
              {GROUP_SHORT[entry.group] && <span className="mr-[0.4em]">{GROUP_SHORT[entry.group]}</span>}
              {entry.metrics.map((metric, i) => (
                <span key={metric.id} className="tabular font-bold">
                  {i > 0 && ' '}
                  {value(metric, snapshot)}
                </span>
              ))}
            </span>
          ))}
        </div>
      ))}
    </div>
  );
}

/** Places the readout at x% / y% of its box, keeping it fully inside. */
export function OverlayPlacement({ settings, children }: { settings: OverlaySettings; children: React.ReactNode }) {
  return (
    // w-max: anchored at the right edge the box would otherwise shrink and wrap.
    <div className="absolute w-max whitespace-nowrap" style={{ left: `${settings.x}%`, top: `${settings.y}%`, transform: `translate(-${settings.x}%, -${settings.y}%)` }}>
      {children}
    </div>
  );
}
