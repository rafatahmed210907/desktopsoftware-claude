import { Lock, Play, RefreshCw, RotateCcw, Search, ShieldAlert, Square } from 'lucide-react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { messageOf } from '../../lib/errors';
import { notify } from '../../stores/notificationStore';
import { START_TYPE_LABEL } from '../../types/monitor';
import type { ServiceInfo, ServicesView, StartType } from '../../types/monitor';
import { IconButton } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { EmptyState, Skeleton, StatusDot } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { SegmentedControl } from '../ui/SegmentedControl';
import type { Tone } from '../ui/tone';
import { VirtualList } from '../ui/VirtualList';

type Filter = 'all' | 'running' | 'stopped' | 'changed';

/** One column template for the header and every row, so they line up. */
const COLUMNS = 'grid grid-cols-[minmax(0,1fr)_104px_176px_112px] items-center gap-3';
const EDITABLE: StartType[] = ['automatic', 'delayed', 'manual', 'disabled'];

const STATE: Record<ServiceInfo['state'], { label: string; tone: Tone }> = {
  running: { label: 'Running', tone: 'good' },
  stopped: { label: 'Stopped', tone: 'neutral' },
  startPending: { label: 'Starting', tone: 'warn' },
  stopPending: { label: 'Stopping', tone: 'warn' },
  paused: { label: 'Paused', tone: 'warn' },
  other: { label: 'Unknown', tone: 'neutral' },
};

type Pending =
  | { kind: 'stop'; service: ServiceInfo }
  | { kind: 'disable'; service: ServiceInfo };

/**
 * Windows services: status, start type and start/stop. Changing a start
 * type saves the original first, so "Revert" restores it exactly. Services
 * Windows depends on are locked.
 */
export function ServicesPage() {
  const [view, setView] = useState<ServicesView | null>(null);
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<Filter>('all');
  const [busy, setBusy] = useState<string | null>(null);
  const [pending, setPending] = useState<Pending | null>(null);
  const [elevated, setElevated] = useState(false);

  const load = useCallback(() => {
    invoke<ServicesView>('services_list')
      .then(setView)
      .catch((err) => {
        notify('high', 'Could not list services', messageOf(err));
        setView({ services: [], changed: {} });
      });
  }, []);

  useEffect(() => {
    load();
    invoke<boolean>('app_is_elevated').then((value) => setElevated(value === true)).catch(() => {});
  }, [load]);

  const shown = useMemo(() => {
    const needle = query.toLowerCase();
    return (view?.services ?? []).filter(
      (service) =>
        (filter === 'all' ||
          (filter === 'running'
            ? service.state === 'running'
            : filter === 'stopped'
              ? service.state === 'stopped'
              : service.name in (view?.changed ?? {}))) &&
        `${service.displayName} ${service.name} ${service.description}`.toLowerCase().includes(needle),
    );
  }, [view, query, filter]);

  const run = async (service: ServiceInfo, action: 'start' | 'stop' | 'restart') => {
    setBusy(service.name);
    try {
      await invoke('service_control', { name: service.name, action });
      notify('medium', action === 'start' ? `${service.displayName} started` : action === 'stop' ? `${service.displayName} stopped` : `${service.displayName} restarted`);
    } catch (err) {
      notify('high', action === 'start' ? `Couldn't start ${service.displayName}` : action === 'stop' ? `Couldn't stop ${service.displayName}` : `Couldn't restart ${service.displayName}`, messageOf(err));
    } finally {
      setBusy(null);
      load();
    }
  };

  const setStart = async (service: ServiceInfo, startType: StartType) => {
    setBusy(service.name);
    try {
      await invoke('service_set_start_type', { name: service.name, startType });
      notify('medium', `${service.displayName}: ${START_TYPE_LABEL[startType]}`, 'The original setting was saved; use Revert to restore it.');
    } catch (err) {
      notify('high', `Couldn't change ${service.displayName}`, messageOf(err));
    } finally {
      setBusy(null);
      load();
    }
  };

  const revert = async (service: ServiceInfo) => {
    setBusy(service.name);
    try {
      const original = await invoke<StartType>('service_revert', { name: service.name });
      notify('low', `${service.displayName} reverted`, `Start type is ${START_TYPE_LABEL[original]} again.`);
    } catch (err) {
      notify('high', `Couldn't revert ${service.displayName}`, messageOf(err));
    } finally {
      setBusy(null);
      load();
    }
  };

  const changedCount = Object.keys(view?.changed ?? {}).length;

  return (
    <div className="flex flex-col gap-4">
      {!elevated && (
        <p className="callout callout-warn flex items-center gap-2 text-[12.5px] text-text">
          <ShieldAlert size={14} className="text-warn" aria-hidden />
          Viewing works for everyone; starting, stopping and changing services needs administrator rights.
        </p>
      )}
      <GlassCard padded={false} className="overflow-hidden">
        <div className="flex flex-wrap items-center gap-3 border-b border-border px-4 py-3">
          <label className="relative min-w-[220px] flex-1">
            <Search size={14} className="absolute left-3 top-1/2 -translate-y-1/2 text-faint" aria-hidden />
            <input className="field w-full pl-9" placeholder="Search services" value={query} onChange={(event) => setQuery(event.target.value)} aria-label="Search services" />
          </label>
          <SegmentedControl
            label="Filter"
            size="sm"
            value={filter}
            onChange={setFilter}
            options={[
              { value: 'all', label: `All (${view?.services.length ?? 0})` },
              { value: 'running', label: `Running (${view?.services.filter((service) => service.state === 'running').length ?? 0})` },
              { value: 'stopped', label: `Stopped (${view?.services.filter((service) => service.state === 'stopped').length ?? 0})` },
              { value: 'changed', label: `Changed by me (${changedCount})` },
            ]}
          />
          <IconButton icon={RefreshCw} label="Refresh services" onClick={load} />
        </div>
        {view === null ? (
          <div className="flex flex-col gap-2 p-4">
            {Array.from({ length: 10 }, (_, i) => (
              <Skeleton key={i} className="h-12 w-full" />
            ))}
          </div>
        ) : shown.length === 0 ? (
          <EmptyState icon={Search} title={filter === 'changed' ? "You haven't changed any services" : 'No services match'} description="Services you change here can be reverted from the Changed filter." />
        ) : (
          <>
          <div className={`${COLUMNS} border-b border-border px-6 py-2 text-[11px] font-semibold uppercase tracking-wide text-faint`} role="presentation">
            <span>Service</span>
            <span>Status</span>
            <span>Start type</span>
            <span className="text-right">Actions</span>
          </div>
          <VirtualList
            className="h-[600px] px-3 py-2"
            label="Services"
            items={shown}
            rowHeight={62}
            getKey={(service) => service.name}
            renderRow={(service) => {
              const state = STATE[service.state];
              const original = view.changed[service.name];
              const locked = service.protected || !EDITABLE.includes(service.startType);
              const working = busy === service.name;
              return (
                <div className={`${COLUMNS} h-[58px] rounded-[12px] px-3 transition-colors hover:bg-[var(--hover)]`}>
                  <div className="min-w-0">
                    <p className="flex items-center gap-1.5 truncate text-[12.5px] font-semibold text-text">
                      {service.displayName}
                      {service.protected && <Lock size={11} className="shrink-0 text-faint" aria-label="Protected: Windows needs this service" />}
                    </p>
                    <p className="truncate text-[11px] text-faint" title={service.description}>
                      <span className="font-mono">{service.name}</span>
                      {service.description && ` · ${service.description}`}
                    </p>
                  </div>
                  <StatusDot tone={state.tone}>{state.label}</StatusDot>
                  <select
                    className="field h-8 w-full text-[12px]"
                    value={service.startType}
                    disabled={locked || working}
                    aria-label={`Start type for ${service.displayName}`}
                    onChange={(event) => {
                      const next = event.target.value as StartType;
                      if (next === 'disabled') setPending({ kind: 'disable', service });
                      else void setStart(service, next);
                    }}
                  >
                    {(locked ? [service.startType] : EDITABLE).map((type) => (
                      <option key={type} value={type}>
                        {START_TYPE_LABEL[type]}
                      </option>
                    ))}
                  </select>
                  <div className="flex items-center justify-end gap-1">
                    {original && (
                      <IconButton icon={RotateCcw} label={`Revert to ${START_TYPE_LABEL[original]}`} className="h-7 w-7 text-accent" disabled={working} onClick={() => void revert(service)} />
                    )}
                    {service.state === 'running' ? (
                      <>
                        <IconButton icon={RefreshCw} label={`Restart ${service.displayName}`} className="h-7 w-7" disabled={working || service.protected || !service.canStop} onClick={() => void run(service, 'restart')} />
                        <IconButton icon={Square} label={`Stop ${service.displayName}`} className="h-7 w-7 hover:text-bad" disabled={working || service.protected || !service.canStop} onClick={() => setPending({ kind: 'stop', service })} />
                      </>
                    ) : (
                      <IconButton icon={Play} label={`Start ${service.displayName}`} className="h-7 w-7" disabled={working || service.startType === 'disabled'} onClick={() => void run(service, 'start')} />
                    )}
                  </div>
                </div>
              );
            }}
          />
          </>
        )}
      </GlassCard>

      <ConfirmDialog
        open={pending !== null}
        tone="danger"
        title={pending?.kind === 'stop' ? `Stop ${pending.service.displayName}?` : `Disable ${pending?.service.displayName}?`}
        body={
          pending?.kind === 'stop'
            ? 'Apps that rely on this service may stop working until it starts again.'
            : 'It will no longer start, even when an app needs it. The current setting is saved so you can revert it.'
        }
        confirmLabel={pending?.kind === 'stop' ? 'Stop service' : 'Disable'}
        onCancel={() => setPending(null)}
        onConfirm={() => {
          if (!pending) return;
          const { kind, service } = pending;
          setPending(null);
          if (kind === 'stop') void run(service, 'stop');
          else void setStart(service, 'disabled');
        }}
      />
    </div>
  );
}
