import { motion } from 'motion/react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { formatBytes } from '../../lib/format';
import { squarify } from '../../lib/treemap';

export interface TreemapItem {
  key: string;
  label: string;
  value: number;
  color: string;
  /** Folders can be drilled into. */
  drillable: boolean;
}

const GAP = 3;

/**
 * Interactive squarified treemap. Tiles animate to their new layout when
 * the data changes (drilling in or out), show name and size when there is
 * room, and are keyboard reachable.
 */
export function Treemap({
  items,
  label,
  onActivate,
  onContextMenu,
}: {
  items: TreemapItem[];
  label: string;
  onActivate: (item: TreemapItem) => void;
  onContextMenu: (item: TreemapItem, position: { x: number; y: number }) => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });

  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setSize({ width: entry.contentRect.width, height: entry.contentRect.height });
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const rects = useMemo(() => squarify(items, (item) => item.value, size.width, size.height), [items, size]);
  const total = items.reduce((sum, item) => sum + item.value, 0);

  return (
    <div ref={ref} className="relative h-full min-h-[320px] w-full overflow-hidden rounded-[var(--r-md)]" role="group" aria-label={label}>
      {rects.map(({ item, x, y, width, height }) => {
        const w = Math.max(0, width - GAP);
        const h = Math.max(0, height - GAP);
        const roomy = w > 72 && h > 34;
        const share = total > 0 ? Math.round((item.value / total) * 100) : 0;
        return (
          <motion.button
            key={item.key}
            type="button"
            layout
            initial={{ opacity: 0, scale: 0.96 }}
            animate={{ opacity: 1, scale: 1, left: x, top: y, width: w, height: h }}
            transition={{ type: 'spring', stiffness: 260, damping: 30 }}
            onClick={() => onActivate(item)}
            onContextMenu={(event) => {
              event.preventDefault();
              onContextMenu(item, { x: event.clientX, y: event.clientY });
            }}
            onKeyDown={(event) => {
              if (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')) {
                event.preventDefault();
                const rect = event.currentTarget.getBoundingClientRect();
                onContextMenu(item, { x: rect.left + 12, y: rect.top + 12 });
              }
            }}
            title={`${item.label} · ${formatBytes(item.value)} (${share}%)`}
            aria-label={`${item.label}, ${formatBytes(item.value)}, ${share}%${item.drillable ? ', folder' : ''}`}
            className="group absolute overflow-hidden rounded-[10px] text-left outline-none transition-[filter] hover:brightness-110 focus-visible:ring-2 focus-visible:ring-[var(--text)]"
            style={{
              background: `linear-gradient(160deg, color-mix(in srgb, ${item.color} 92%, white), ${item.color})`,
              boxShadow: 'inset 0 1px 0 rgb(255 255 255 / 0.35), inset 0 0 0 1px rgb(255 255 255 / 0.12)',
            }}
          >
            {roomy && (
              <span className="pointer-events-none absolute inset-0 flex flex-col justify-end p-2 text-white" style={{ textShadow: '0 1px 2px rgb(0 0 0 / 0.35)' }}>
                <span className="truncate text-[12px] font-semibold leading-tight">{item.label}</span>
                <span className="tabular text-[11px] opacity-90">{formatBytes(item.value)}</span>
              </span>
            )}
          </motion.button>
        );
      })}
    </div>
  );
}
