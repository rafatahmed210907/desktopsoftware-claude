import { MonitorX } from 'lucide-react';
import { GlassCard } from '../ui/GlassCard';

/**
 * Driver Booster in the browser preview. A web page can't read this PC's
 * devices, so instead of showing made-up hardware it says so plainly.
 */
export function DriverPreviewNotice() {
  return (
    <GlassCard liquid>
      <div className="flex flex-col items-center gap-3 px-6 py-10 text-center">
        <span className="grid h-14 w-14 place-items-center rounded-[18px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.12)' }}>
          <MonitorX size={26} aria-hidden />
        </span>
        <h2 className="text-[20px] font-semibold tracking-tight text-text">This browser tab can't see your PC</h2>
        <p className="max-w-lg text-[13px] text-muted">
          You're looking at the web preview of the app. Browsers aren't allowed to read your hardware, so Driver Booster shows nothing here rather than
          made-up devices. Open <span className="font-semibold text-text">Windows All-in-One Utility</span> from the taskbar or Start menu to see your real
          devices and drivers.
        </p>
      </div>
    </GlassCard>
  );
}
