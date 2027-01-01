import { Thermometer } from 'lucide-react';

/** A processor tells its temperature only to a driver, and this app has none. */
export function CpuTemperatureHint() {
  return (
    <div className="flex items-start gap-3 rounded-[var(--r-md)] border px-4 py-3 xl:col-span-12" style={{ borderColor: 'rgb(var(--accent-rgb) / 0.35)', background: 'rgb(var(--accent-rgb) / 0.08)' }}>
      <Thermometer size={18} className="mt-0.5 shrink-0 text-accent" aria-hidden />
      <div className="min-w-0 flex-1 text-[12.5px] text-muted">
        <p className="font-semibold text-text">CPU temperature needs one more program</p>
        <p>Windows doesn’t tell how warm this processor is. Keep MSI Afterburner, Core Temp or HWiNFO running in the background, and the temperature shows here and in the overlay by itself. In HWiNFO, turn on Shared Memory Support first.</p>
        <p className="mt-1">The NVIDIA App and AMD Software can show it in their own overlay, but they don’t share it with other programs.</p>
      </div>
    </div>
  );
}
