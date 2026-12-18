import { GlassCard } from '../ui/GlassCard';
import { Skeleton } from '../ui/Display';

/** Shown for the split second a page's code is loading. */
export function PageFallback() {
  return (
    <div className="bento" aria-busy="true" aria-label="Loading page">
      {[6, 3, 3, 4, 4, 4].map((span, index) => (
        <GlassCard key={index} span={span} rows={2}>
          <Skeleton className="h-4 w-1/3" />
          <Skeleton className="mt-3 h-8 w-2/3" />
        </GlassCard>
      ))}
    </div>
  );
}
