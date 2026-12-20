import { CheckCircle2, CircleDashed, Download, Gamepad2, Info, RefreshCw } from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { notify } from '../../stores/notificationStore';
import type { ComponentResult, ComponentsReport, GameComponent } from '../../types/drivers';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { Badge, EmptyState, Skeleton } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { RingGauge } from '../ui/RingGauge';
import { useJobProgress } from './hooks';

/** Runtimes games depend on: detect what is missing, install from official packages. */
export function GameComponentsPage() {
  const [report, setReport] = useState<ComponentsReport | null>(null);
  const [loading, setLoading] = useState(true);
  const [installing, setInstalling] = useState<string[] | null>(null);
  const [confirm, setConfirm] = useState<GameComponent[] | null>(null);
  const progress = useJobProgress(['gameComponents']);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setReport(await invoke<ComponentsReport>('game_components'));
    } catch (error) {
      notify('high', 'Could not check game components', String(error));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const missing = useMemo(() => report?.components.filter((component) => !component.installed) ?? [], [report]);
  const installed = (report?.components.length ?? 0) - missing.length;
  const groups = useMemo(() => {
    const map = new Map<string, GameComponent[]>();
    report?.components.forEach((component) => map.set(component.group, [...(map.get(component.group) ?? []), component]));
    return [...map.entries()];
  }, [report]);

  const runInstall = async (components: GameComponent[]) => {
    setConfirm(null);
    setInstalling(components.map((component) => component.id));
    try {
      const results = await invoke<ComponentResult[]>('game_components_install', { ids: components.map((component) => component.id) });
      const ok = results.filter((result) => result.ok).length;
      notify(ok === results.length ? 'low' : 'high', `${ok} of ${results.length} components installed`, results.find((result) => !result.ok)?.message);
    } catch (error) {
      notify('high', 'Install failed', String(error));
    } finally {
      setInstalling(null);
      void load();
    }
  };

  const total = report?.components.length ?? 0;

  return (
    <div className="flex flex-col gap-4">
      <GlassCard liquid>
        <div className="flex flex-wrap items-center gap-6">
          <RingGauge value={report ? (installed / Math.max(total, 1)) * 100 : null} size={96} stroke={9} tone={missing.length ? 'accent' : 'good'} label="Game components installed">
            <span className="flex flex-col items-center">
              <span className="tabular text-[22px] font-semibold text-text">{report ? `${installed}/${total}` : '–'}</span>
              <span className="text-[10px] uppercase tracking-wider text-muted">installed</span>
            </span>
          </RingGauge>
          <div className="min-w-0 flex-1">
            <h2 className="text-[20px] font-semibold tracking-tight text-text">
              {!report ? 'Checking game components…' : missing.length === 0 ? 'Every game component is installed.' : `${missing.length} optional component${missing.length === 1 ? '' : 's'} not installed`}
            </h2>
            <p className="mt-1 text-[12.5px] text-muted">
              {progress?.message ?? 'Runtimes some games need. Nothing is broken if one is missing: install it when a game reports a missing DLL, or install all to be ready. Official packages via winget.'}
            </p>
          </div>
          <div className="flex gap-2">
            <Button icon={RefreshCw} onClick={() => void load()} loading={loading && report !== null}>
              Recheck
            </Button>
            {missing.length > 0 && (
              <Button variant="primary" icon={Download} disabled={!report?.wingetAvailable || installing !== null} loading={installing !== null} onClick={() => setConfirm(missing)}>
                Install all
              </Button>
            )}
          </div>
        </div>
      </GlassCard>

      <p className="flex items-start gap-2 px-1 text-[12px] text-muted">
        <Info size={14} className="mt-0.5 shrink-0 text-accent" aria-hidden />
        <span>
          These are not part of your graphics or chipset drivers (NVIDIA, AMD and Intel drivers are on the Scan page). XNA and OpenAL, for example, are only used by
          particular games.
        </span>
      </p>

      {report && !report.wingetAvailable && (
        <p className="rounded-[var(--r-md)] px-4 py-3 text-[12.5px] text-muted" style={{ background: 'rgb(var(--warn-rgb) / 0.08)' }}>
          winget (App Installer) is not available, so components can't be installed from here. Install <span className="font-semibold text-text">App Installer</span> from the Microsoft Store, then recheck.
        </p>
      )}

      {loading && !report ? (
        <GlassCard>
          <div className="flex flex-col gap-2">
            {Array.from({ length: 6 }, (_, index) => (
              <Skeleton key={index} className="h-14 w-full" />
            ))}
          </div>
        </GlassCard>
      ) : report && report.components.length === 0 ? (
        <GlassCard>
          <EmptyState icon={Gamepad2} title="No components to check" />
        </GlassCard>
      ) : (
        <div className="grid gap-4 xl:grid-cols-2">
          {groups.map(([group, components]) => (
            <GlassCard key={group} title={group} subtitle={`${components.filter((component) => component.installed).length} of ${components.length} installed`}>
              <ul className="flex flex-col gap-2">
                {components.map((component) => (
                  <li key={component.id} className="flex items-center gap-3 rounded-[var(--r-md)] px-3.5 py-3" style={{ background: 'var(--surface-sunken)' }}>
                    {component.installed ? <CheckCircle2 size={18} className="shrink-0 text-good" aria-hidden /> : <CircleDashed size={18} className="shrink-0 text-faint" aria-hidden />}
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-[13px] font-semibold text-text">{component.name}</p>
                      <p className="truncate text-[11.5px] text-muted">{component.description}</p>
                    </div>
                    {component.installed ? (
                      <Badge tone="good">{component.version ?? 'Installed'}</Badge>
                    ) : (
                      <Button
                        size="sm"
                        variant="primary"
                        icon={Download}
                        disabled={!report?.wingetAvailable || installing !== null}
                        loading={installing?.includes(component.id) ?? false}
                        onClick={() => setConfirm([component])}
                      >
                        Install
                      </Button>
                    )}
                  </li>
                ))}
              </ul>
            </GlassCard>
          ))}
        </div>
      )}

      <ConfirmDialog
        open={confirm !== null}
        title={confirm && confirm.length === 1 ? `Install ${confirm[0]?.name}?` : `Install ${confirm?.length ?? 0} components?`}
        body="Downloads the official installer with winget and runs it silently, accepting the package's license terms. Some installers show a Windows permission prompt."
        confirmLabel="Install"
        onCancel={() => setConfirm(null)}
        onConfirm={() => confirm && void runInstall(confirm)}
      />
    </div>
  );
}
