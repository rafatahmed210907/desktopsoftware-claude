import { AlertTriangle, FileText, Ghost, MonitorSmartphone, Network, RefreshCcw, RotateCcw, Trash2, VolumeX } from 'lucide-react';
import { motion } from 'motion/react';
import { useState } from 'react';
import type { ComponentType } from 'react';
import { cn } from '../../lib/cn';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { staggerChildren, fadeRise } from '../../lib/motion';
import { notify } from '../../stores/notificationStore';
import { useDriverStore } from '../../stores/driverStore';
import { useUiStore } from '../../stores/uiStore';
import type { DisplayStatus, FixReport, GhostDevice } from '../../types/drivers';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { EmptyState } from '../ui/Display';
import { Dialog } from '../ui/Dialog';
import { GlassCard } from '../ui/GlassCard';
import { AdminBanner } from './AdminBanner';
import { FixReportDialog } from './FixReportDialog';
import { NetworkFixDialog, type NetworkExtras } from './NetworkFixDialog';
import { NewSpot } from '../ui/NewMark';
import { RepairWindowsCard } from './RepairWindowsCard';
import { useElevated } from './hooks';
import { CATEGORY_META } from './meta';

type Icon = ComponentType<{ size?: number; className?: string; 'aria-hidden'?: boolean }>;

function ToolCard({ icon: Icon, title, body, onRun, busy, disabled, large }: { icon: Icon; title: string; body: string; onRun: () => void; busy?: boolean; disabled?: boolean; large?: boolean }) {
  return (
    <motion.button
      variants={fadeRise}
      type="button"
      onClick={onRun}
      disabled={disabled || busy}
      {...(disabled ? {} : { whileHover: { y: -3 }, whileTap: { scale: 0.98 } })}
      className={cn(
        'panel glass group flex text-left outline-none transition-colors focus-visible:ring-2 focus-visible:ring-accent disabled:opacity-60',
        large ? 'min-h-[176px] flex-col justify-between p-5' : 'items-center gap-3.5 p-4',
      )}
    >
      <span className={cn('grid shrink-0 place-items-center rounded-[14px] text-accent transition-transform group-hover:scale-105', large ? 'h-12 w-12' : 'h-10 w-10')} style={{ background: 'rgb(var(--accent-rgb) / 0.12)' }}>
        <Icon size={large ? 22 : 18} className={busy ? 'animate-pulse' : ''} aria-hidden />
      </span>
      <span className="min-w-0">
        <span className="block text-[14px] font-semibold text-text">{busy ? 'Working…' : title}</span>
        <span className="mt-1 block text-[12px] text-muted">{body}</span>
      </span>
    </motion.button>
  );
}

/** Hot-fix tools for common hardware problems. */
export function DriverToolsPage() {
  const elevated = useElevated();
  const navigate = useUiStore((s) => s.navigate);
  const report = useDriverStore((s) => s.report);
  const scan = useDriverStore((s) => s.scan);
  const [running, setRunning] = useState<string | null>(null);
  const [result, setResult] = useState<FixReport | null>(null);
  const [confirmFix, setConfirmFix] = useState<'sound' | 'network' | null>(null);
  const [errorsOpen, setErrorsOpen] = useState(false);
  const [ghosts, setGhosts] = useState<GhostDevice[] | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [confirmGhosts, setConfirmGhosts] = useState(false);
  const [display, setDisplay] = useState<DisplayStatus | null>(null);

  const problems = report?.items.filter((item) => item.status === 'problem' || item.status === 'missing') ?? [];

  const runFix = async (tool: 'sound' | 'network' | 'rescan', extras?: NetworkExtras) => {
    setConfirmFix(null);
    setRunning(tool);
    try {
      setResult(await invoke<FixReport>('drivers_fix', { tool, ...extras }));
    } catch (error) {
      notify('high', 'Fix failed', messageOf(error));
    } finally {
      setRunning(null);
    }
  };

  const openGhosts = async () => {
    setRunning('ghosts');
    try {
      const list = await invoke<GhostDevice[]>('drivers_ghosts');
      setGhosts(list);
      setSelected(new Set(list.map((ghost) => ghost.deviceId)));
    } catch (error) {
      notify('high', 'Could not list devices', messageOf(error));
    } finally {
      setRunning(null);
    }
  };

  const removeGhosts = async () => {
    setConfirmGhosts(false);
    setRunning('ghosts');
    try {
      const fix = await invoke<FixReport>('drivers_ghosts_remove', { deviceIds: [...selected] });
      setGhosts(null);
      setResult(fix);
    } catch (error) {
      notify('high', 'Clean up failed', messageOf(error));
    } finally {
      setRunning(null);
    }
  };

  const openDisplay = async () => {
    setRunning('display');
    try {
      setDisplay(await invoke<DisplayStatus>('drivers_display_status'));
    } catch (error) {
      notify('high', 'Could not read display adapters', messageOf(error));
    } finally {
      setRunning(null);
    }
  };

  const exportReport = async () => {
    setRunning('report');
    try {
      const path = await invoke<string>('drivers_export_report');
      await invoke('file_open', { path });
    } catch (error) {
      notify('high', 'Export failed', messageOf(error));
    } finally {
      setRunning(null);
    }
  };

  const restartDevice = async (deviceId: string) => {
    try {
      setResult(await invoke<FixReport>('drivers_restart_device', { deviceId }));
    } catch (error) {
      notify('high', 'Restart failed', messageOf(error));
    }
  };

  const needsAdmin = elevated === false;

  return (
    <div className="flex flex-col gap-4">
      {needsAdmin && <AdminBanner what="Repairs restart services and devices." />}

      <div>
        <p className="label-caps mb-2.5">Hot fixes</p>
        <motion.div variants={staggerChildren} initial="hidden" animate="show" className="grid gap-3 md:grid-cols-3">
          <ToolCard large icon={VolumeX} title="Fix no sound" body="Restarts Windows Audio and the audio endpoint service, and restarts audio devices that report errors." busy={running === 'sound'} disabled={needsAdmin} onRun={() => setConfirmFix('sound')} />
          <ToolCard large icon={Network} title="Fix network failure" body="Flushes DNS, resets Winsock and TCP/IP, and restarts network adapters that report errors." busy={running === 'network'} disabled={needsAdmin} onRun={() => setConfirmFix('network')} />
          <ToolCard large icon={AlertTriangle} title="Fix device errors" body={report ? `${problems.length} device${problems.length === 1 ? '' : 's'} with errors from the last scan.` : 'Run a scan first to find devices with errors.'} onRun={() => (report ? setErrorsOpen(true) : navigate('driverScan'))} />
        </motion.div>
      </div>

      <NewSpot id="repairWindows">
        <RepairWindowsCard disabled={elevated !== true} />
      </NewSpot>

      <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-4">
        <ToolCard icon={Ghost} title="Clean invalid device data" body="Remove disconnected devices Windows still remembers." busy={running === 'ghosts'} onRun={() => void openGhosts()} />
        <ToolCard icon={MonitorSmartphone} title="Fix bad resolution" body="Check whether the graphics driver is missing." busy={running === 'display'} onRun={() => void openDisplay()} />
        <ToolCard icon={RefreshCcw} title="Scan for hardware changes" body="Detect newly connected or reset devices." busy={running === 'rescan'} disabled={needsAdmin} onRun={() => void runFix('rescan')} />
        <ToolCard icon={FileText} title="System information" body="Export every device and driver to a text report." busy={running === 'report'} onRun={() => void exportReport()} />
      </div>

      <ConfirmDialog
        open={confirmFix === 'sound'}
        title="Fix no sound?"
        body="Audio stops for a few seconds while the audio services restart."
        confirmLabel="Run fix"
        onCancel={() => setConfirmFix(null)}
        onConfirm={() => void runFix('sound')}
      />
      <NetworkFixDialog open={confirmFix === 'network'} onClose={() => setConfirmFix(null)} onRun={(extras) => void runFix('network', extras)} />

      <Dialog open={errorsOpen} onClose={() => setErrorsOpen(false)} title="Devices with errors" description="Restart a device to retry it, or update its driver from Scan." width="lg" footer={<Button onClick={() => setErrorsOpen(false)}>Close</Button>}>
        {problems.length === 0 ? (
          <EmptyState icon={AlertTriangle} title="No device errors" description="Every device started normally in the last scan." />
        ) : (
          <ul className="flex max-h-[50vh] flex-col gap-2 overflow-auto">
            {problems.map((item) => {
              const Icon = CATEGORY_META[item.device.category].icon;
              return (
                <li key={item.device.deviceId} className="flex items-center gap-3 rounded-[var(--r-sm)] p-2.5" style={{ background: 'var(--surface-sunken)' }}>
                  <Icon size={16} className="shrink-0 text-warn" aria-hidden />
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[12.5px] font-semibold text-text">{item.device.name}</p>
                    <p className="text-[11.5px] text-muted">
                      Code {item.device.problemCode}: {item.device.problem}
                    </p>
                  </div>
                  <Button size="sm" icon={RotateCcw} disabled={needsAdmin} onClick={() => void restartDevice(item.device.deviceId)}>
                    Restart
                  </Button>
                </li>
              );
            })}
          </ul>
        )}
      </Dialog>

      <Dialog
        open={ghosts !== null}
        onClose={() => setGhosts(null)}
        title="Clean invalid device data"
        description={ghosts?.length ? `${ghosts.length} devices are remembered but not connected. Removed devices come back if you plug them in again.` : undefined}
        width="lg"
        footer={
          <>
            <Button variant="ghost" onClick={() => setGhosts(null)}>
              Cancel
            </Button>
            <Button variant="danger" icon={Trash2} disabled={selected.size === 0 || needsAdmin} onClick={() => setConfirmGhosts(true)}>
              Remove {selected.size}
            </Button>
          </>
        }
      >
        {ghosts && ghosts.length === 0 ? (
          <EmptyState icon={Ghost} title="No invalid device data" description="Windows isn't holding on to any disconnected devices." />
        ) : (
          <div className="flex flex-col gap-2">
            {needsAdmin && <p className="text-[12px] text-warn">Removing devices needs administrator rights.</p>}
            <label className="flex items-center gap-2 text-[12px] text-muted">
              <input type="checkbox" checked={ghosts !== null && selected.size === ghosts.length} onChange={(event) => setSelected(event.target.checked ? new Set(ghosts?.map((ghost) => ghost.deviceId)) : new Set())} />
              Select all
            </label>
            <ul className="flex max-h-[45vh] flex-col gap-1 overflow-auto pr-1">
              {ghosts?.map((ghost) => {
                const Icon = CATEGORY_META[ghost.category].icon;
                return (
                  <li key={ghost.deviceId}>
                    <label className="flex cursor-pointer items-center gap-2.5 rounded-[var(--r-sm)] px-2.5 py-2 hover:bg-[var(--hover)]">
                      <input
                        type="checkbox"
                        checked={selected.has(ghost.deviceId)}
                        onChange={(event) =>
                          setSelected((current) => {
                            const next = new Set(current);
                            if (event.target.checked) next.add(ghost.deviceId);
                            else next.delete(ghost.deviceId);
                            return next;
                          })
                        }
                      />
                      <Icon size={14} className="shrink-0 text-faint" aria-hidden />
                      <span className="min-w-0 flex-1 truncate text-[12.5px] text-text">{ghost.name}</span>
                      <span className="text-[11px] text-faint">{ghost.class || CATEGORY_META[ghost.category].label}</span>
                    </label>
                  </li>
                );
              })}
            </ul>
          </div>
        )}
      </Dialog>

      <ConfirmDialog
        open={confirmGhosts}
        tone="danger"
        title={`Remove ${selected.size} disconnected devices?`}
        body="Their entries are removed from Device Manager. Any of them comes back automatically when the hardware is connected again."
        confirmLabel="Remove"
        onCancel={() => setConfirmGhosts(false)}
        onConfirm={() => void removeGhosts()}
      />

      <Dialog
        open={display !== null}
        onClose={() => setDisplay(null)}
        title="Display adapters"
        description={display?.basicDriver ? 'Windows is using the Microsoft Basic Display Adapter, which limits resolution and refresh rate. Install the graphics driver to fix it.' : 'A graphics driver is installed. If the resolution is still wrong, check for a newer driver.'}
        footer={
          <>
            <Button variant="ghost" onClick={() => setDisplay(null)}>
              Close
            </Button>
            <Button
              variant="primary"
              onClick={() => {
                setDisplay(null);
                navigate('driverScan');
                void scan();
              }}
            >
              Check for display drivers
            </Button>
          </>
        }
      >
        <ul className="flex flex-col gap-1.5 text-[12.5px]">
          {display?.adapters.map((adapter) => (
            <li key={adapter} className="rounded-[var(--r-sm)] px-3 py-2 text-text" style={{ background: 'var(--surface-sunken)' }}>
              {adapter}
            </li>
          ))}
          {display?.problems.map((problem) => (
            <li key={problem} className="text-bad">
              {problem}
            </li>
          ))}
        </ul>
      </Dialog>

      <FixReportDialog report={result} onClose={() => setResult(null)} />

      {report === null && (
        <GlassCard>
          <p className="text-[12.5px] text-muted">Tip: run a scan first so the device tools know which devices have problems.</p>
        </GlassCard>
      )}
    </div>
  );
}
