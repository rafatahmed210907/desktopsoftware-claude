import { AlertTriangle, Info, Search, SlidersHorizontal, Sparkles, Undo2 } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import type { ReactNode } from 'react';
import { useControlLevel } from '../../stores/controlLevel';
import type { ControlLevel } from '../../stores/controlLevel';
import { useUiStore } from '../../stores/uiStore';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { Button } from '../ui/Button';
import { Skeleton } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { SegmentedControl } from '../ui/SegmentedControl';
import { ResetButton } from './ResetButton';
import { useSwitchLevel, useWidgetOptions, useWidgetRefresh } from './useWidgets';

/** A message in the page: `bad` for a failure, `warn` for a caution. */
export function Note({ tone, children }: { tone: 'bad' | 'warn'; children: ReactNode }) {
  const Icon = tone === 'bad' ? AlertTriangle : Info;
  return (
    <div
      role={tone === 'bad' ? 'alert' : 'note'}
      className="flex items-start gap-3 rounded-[var(--r-md)] border px-4 py-3 text-[12.5px] text-text"
      style={{ borderColor: `rgb(var(--${tone}-rgb) / 0.35)`, background: `rgb(var(--${tone}-rgb) / 0.08)` }}
    >
      <Icon size={16} className="mt-0.5 shrink-0" style={{ color: `var(--${tone})` }} aria-hidden />
      <div className="min-w-0 flex-1">{children}</div>
    </div>
  );
}

const LEVELS: { value: ControlLevel; label: string; icon: typeof Sparkles }[] = [
  { value: 'minimal', label: 'Minimal control', icon: Sparkles },
  { value: 'advanced', label: 'Advanced control', icon: SlidersHorizontal },
];

/** Above every page: how much is shown, Undo, and the search. */
function Strip({ options }: { options: WidgetOptions | null }) {
  const level = useControlLevel((s) => s.level);
  const switchLevel = useSwitchLevel();
  const undo = useWidgetsStore((s) => s.undo);
  const steps = useWidgetsStore((s) => s.steps.length);
  const setSearchOpen = useUiStore((s) => s.setSearchOpen);
  return (
    // Above everything that scrolls below it, for the eye and for the mouse.
    <div className="sticky top-0 z-20">
      <div aria-hidden className="absolute inset-x-0 -top-3 bottom-1/2 backdrop-blur-xl [mask-image:linear-gradient(to_right,transparent,black_28px,black_calc(100%-28px),transparent)]" />
      <div className="glass-raised relative flex flex-wrap items-center gap-2 rounded-full p-1.5" style={{ background: 'color-mix(in srgb, var(--bg) 96%, transparent)' }}>
        <SegmentedControl label="How much to show" options={LEVELS} value={level} onChange={switchLevel} />
        <span className="flex-1" />
        <AnimatePresence initial={false}>
          {steps > 0 && (
            <motion.span initial={{ opacity: 0, x: 8 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: 8 }}>
              <Button variant="secondary" icon={Undo2} onClick={undo}>Undo last change</Button>
            </motion.span>
          )}
        </AnimatePresence>
        <ResetButton options={options} />
        <Button variant="ghost" icon={Search} onClick={() => setSearchOpen(true)}>Find an option</Button>
      </div>
    </div>
  );
}

/** Shared by all pages: the strip on top, loading and failures. */
export function WidgetsFrame({ children }: { children: (options: WidgetOptions) => ReactNode }) {
  useWidgetRefresh();
  const status = useWidgetsStore((s) => s.status);
  const error = useWidgetsStore((s) => s.error);
  const busy = useWidgetsStore((s) => s.busy);
  const repair = useWidgetsStore((s) => s.repair);
  const options = useWidgetOptions();
  return (
    <div className="flex flex-col gap-4">
      <Strip options={options} />
      {error && <Note tone="bad">{error}</Note>}
      {status?.optionsError && (
        <Note tone="bad">
          <p>The settings of the widgets can’t be read. Start with new ones to use them again. The old file is kept as config.broken.toml.</p>
          <p className="mt-1 text-[11.5px] text-muted">{status.optionsError}</p>
          <div className="mt-2.5">
            <Button size="sm" variant="primary" loading={busy === 'repair'} disabled={busy !== null && busy !== 'repair'} onClick={() => void repair()}>
              Start with new settings
            </Button>
          </div>
        </Note>
      )}
      {options ? children(options) : !error && !status?.optionsError && (
        <GlassCard>
          <Skeleton className="aspect-video w-full" />
        </GlassCard>
      )}
    </div>
  );
}
