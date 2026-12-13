import type { Metric } from '../../types/metrics';
import { metricReason, metricValue } from '../../types/metrics';

interface MetricValueProps<T> {
  metric: Metric<T>;
  format: (value: T) => string;
}

/**
 * Renders a metric or, when unavailable, an explicit dash with the reason
 * as a tooltip. Never shows a fabricated zero.
 */
export function MetricValue<T>({ metric, format }: MetricValueProps<T>) {
  const value = metricValue(metric);
  if (value === undefined) {
    return (
      <span
        className="text-muted"
        title={metricReason(metric)}
        aria-label={`Unavailable: ${metricReason(metric) ?? 'no data'}`}
      >
        —
      </span>
    );
  }
  return <span className="numeric">{format(value)}</span>;
}
