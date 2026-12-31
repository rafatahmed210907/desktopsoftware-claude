import { CheckCircle2, Clock, CloudOff, Download, ShieldCheck } from 'lucide-react';
import { motion } from 'motion/react';
import { useEffect, useMemo, useState } from 'react';
import { cn } from '../../lib/cn';
import { formatRelative } from '../../lib/time';
import { notify } from '../../stores/notificationStore';
import { makerUpdates, updateCount, useDriverStore } from '../../stores/driverStore';
import type { DriverCategory, DriverOffer, ScanItem } from '../../types/drivers';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { Badge, EmptyState } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { SegmentedControl } from '../ui/SegmentedControl';
import { Switch } from '../ui/Switch';
import { Tooltip } from '../ui/Tooltip';
import { AdminBanner } from './AdminBanner';
import { DeviceBento } from './DeviceBento';
import { DriverRow } from './DriverRow';
import { useElevated, useJobProgress } from './hooks';
import { HardwareOverview } from './HardwareOverview';
import { CATEGORY_META, CATEGORY_ORDER, STATUS_RANK, groupItems, inventoryItems, scannedItems } from './meta';
import { MakerUpdates, Sources } from './MakerUpdates';
import { ScanRing } from './ScanRing';

type Filter = 'attention' | 'upToDate' | 'ignored' | 'all';

const FILTERS: { value: Filter; label: string }[] = [
  { value: 'attention', label: 'Needs attention' },
  { value: 'upToDate', label: 'Up to date' },
  { value: 'ignored', label: 'Ignored' },
  { value: 'all', label: 'All' },
];

function matches(item: ScanItem, filter: Filter): boolean {
  if (filter === 'all') return true;
  if (filter === 'ignored') return item.ignored;
  if (filter === 'upToDate') return item.status === 'upToDate' && !item.ignored;
  return item.status === 'outdated' || item.status === 'missing' || item.status === 'problem';
}

function Counter({ label, value, tone }: { label: string; value: number | string; tone: 'warn' | 'bad' | 'good' | 'muted' }) {
  const color = tone === 'muted' ? 'var(--muted)' : `var(--${tone})`;
  return (
    <div className="flex flex-col gap-0.5 rounded-[var(--r-md)] px-3.5 py-3" style={{ background: 'var(--surface-sunken)' }}>
      <span className="tabular text-[24px] font-semibold leading-none" style={{ color }}>
        {value}
      </span>
      <span className="text-[11.5px] text-muted">{label}</span>
    </div>
  );
}

/** Driver Updater home: scan, review and update drivers. */
export function DriverScanPage() {
  const { report, inventory, phase, error, loadLast, loadInventory, scan, install, setIgnored } = useDriverStore();
  const elevated = useElevated();
  const progress = useJobProgress(['driverScan', 'driverInstall']);
  const [filter, setFilter] = useState<Filter>('all');
  const [category, setCategory] = useState<DriverCategory | 'all'>('all');
  const [restorePoint, setRestorePoint] = useState(true);
  const [showVirtual, setShowVirtual] = useState(false);
  const [confirm, setConfirm] = useState<DriverOffer[] | null>(null);

  useEffect(() => {
    void loadLast();
    // Devices show right away; Scan adds the online update check.
    void loadInventory();
  }, [loadLast, loadInventory]);

  const allItems = useMemo<ScanItem[]>(() => (report ? scannedItems(report) : inventoryItems(inventory ?? [])), [report, inventory]);
  const virtualCount = allItems.filter((item) => item.device.isVirtual).length;
  const shownItems = useMemo(() => allItems.filter((item) => showVirtual || !item.device.isVirtual), [allItems, showVirtual]);

  const updates = updateCount(report);
  const newer = makerUpdates(report);
  const missing = report?.items.filter((item) => item.status === 'missing').length ?? 0;
  const broken = report?.items.filter((item) => item.status === 'problem').length ?? 0;
  const issues = updates + newer.length + missing + broken;
  const scanning = phase === 'scanning';
  /** Without any answer from Microsoft nobody knows whether there are newer drivers. */
  const unchecked = report !== null && !report.online;

  const allOffers = useMemo<DriverOffer[]>(() => {
    if (!report) return [];
    const matched = report.items.filter((item) => item.status === 'outdated' && item.offer).map((item) => item.offer as DriverOffer);
    return [...matched, ...report.unmatchedOffers];
  }, [report]);

  const categories = useMemo(() => {
    const counts = new Map<DriverCategory, number>();
    groupItems(shownItems).forEach(({ item }) => counts.set(item.device.category, (counts.get(item.device.category) ?? 0) + 1));
    return CATEGORY_ORDER.filter((key) => counts.has(key)).map((key) => ({ key, count: counts.get(key) ?? 0 }));
  }, [shownItems]);

  // Problems first, then by category; identical devices fold into one row.
  const visible = useMemo(() => {
    const rows = shownItems
      .filter((item) => matches(item, filter) && (category === 'all' || item.device.category === category))
      .sort(
        (a, b) =>
          STATUS_RANK[a.status] - STATUS_RANK[b.status] ||
          CATEGORY_ORDER.indexOf(a.device.category) - CATEGORY_ORDER.indexOf(b.device.category) ||
          a.device.name.localeCompare(b.device.name),
      );
    return groupItems(rows);
  }, [shownItems, filter, category]);

  const ringState = scanning ? 'scanning' : !report ? 'idle' : issues > 0 ? 'done-issues' : unchecked ? 'done-unknown' : 'done-clean';
  let headline = 'Scan to check the status of your drivers.';
  if (scanning) headline = 'Scanning…';
  else if (phase === 'installing') headline = 'Updating drivers…';
  else if (unchecked && issues === 0) headline = 'Could not check for driver updates.';
  else if (report && issues === 0) headline = 'Your drivers are in good shape.';
  else if (report) headline = `${issues} driver${issues === 1 ? '' : 's'} need${issues === 1 ? 's' : ''} attention.`;

  let nothingHere = 'Try another filter.';
  if (filter === 'upToDate' && unchecked) nothingHere = 'Updates were not checked, so no driver is known to be up to date.';
  else if (filter === 'attention' && report?.online) nothingHere = 'Every driver here is current according to Microsoft.';
  else if (filter === 'attention') nothingHere = 'No device reports a problem. Updates were not checked.';

  let summary = 'Checks every device with Windows Update, Microsoft’s catalog of signed drivers, and NVIDIA, AMD or Intel.';
  if (report && unchecked) summary = `Scanned ${formatRelative(report.scannedAtMs)}, but Microsoft was not reached: ${report.items.length} devices were only checked for problems. Scan again when you are online.`;
  else if (report) summary = `Last scanned ${formatRelative(report.scannedAtMs)} · ${report.items.length} devices checked`;

  const runInstall = async (offers: DriverOffer[]) => {
    setConfirm(null);
    const outcome = await install(
      offers.map((offer) => offer.updateId),
      restorePoint,
    );
    if (!outcome) return;
    const ok = outcome.results.filter((result) => result.ok).length;
    notify(ok === outcome.results.length ? 'low' : 'high', `${ok} of ${outcome.results.length} drivers updated`, outcome.rebootRequired ? 'Restart your PC to finish.' : undefined);
  };

  return (
    <div className="flex flex-col gap-4">
      {elevated === false && updates > 0 && <AdminBanner what="Installing drivers changes system files." />}

      <GlassCard liquid padded={false} className="relative overflow-hidden">
        <div className="grid gap-6 p-6 lg:grid-cols-[auto_1fr] lg:items-center">
          <div className="flex items-center gap-5">
            {/* Category rail, like a quick legend of what gets checked. */}
            <div className="hidden flex-col gap-1.5 rounded-full p-1.5 md:flex" style={{ background: 'var(--surface-sunken)' }} aria-hidden>
              {(['display', 'audio', 'network', 'storage', 'usb', 'system'] as DriverCategory[]).map((key) => {
                const Icon = CATEGORY_META[key].icon;
                return (
                  <Tooltip key={key} content={CATEGORY_META[key].label} side="right">
                    <span className="grid h-7 w-7 place-items-center rounded-full text-faint">
                      <Icon size={14} aria-hidden />
                    </span>
                  </Tooltip>
                );
              })}
            </div>
            <ScanRing state={ringState} percent={progress?.percent ?? null} issues={issues} onScan={() => void scan()} />
          </div>

          <div className="flex min-w-0 flex-col gap-4">
            <div>
              <motion.h2 key={headline} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} className="text-[22px] font-semibold tracking-tight text-text">
                {headline}
              </motion.h2>
              <p className="mt-1 min-h-[1.25rem] text-[12.5px] text-muted">
                {progress?.message ?? summary}
              </p>
              {scanning && <p className="text-[12px] text-faint">You can leave this page; the scan goes on in the background.</p>}
            </div>
            <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
              <Counter label="Updates available" value={report && !unchecked ? updates + newer.length : '–'} tone={updates + newer.length ? 'warn' : 'muted'} />
              <Counter label="Missing drivers" value={report ? missing : '–'} tone={missing ? 'bad' : 'muted'} />
              <Counter label="Device problems" value={report ? broken : '–'} tone={broken ? 'bad' : 'muted'} />
              <Counter label="Up to date" value={report && !unchecked ? report.items.filter((item) => item.status === 'upToDate').length : '–'} tone={unchecked ? 'muted' : 'good'} />
            </div>
            <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-[12px] text-muted">
              {report && report.sources.length > 0 && <Sources sources={report.sources} />}
              {report && report.sources.length === 0 && !report.online && (
                <span className="inline-flex items-center gap-1.5">
                  <CloudOff size={13} className="text-warn" aria-hidden /> Windows Update not reached
                </span>
              )}
              <span className="inline-flex items-center gap-1.5">
                <ShieldCheck size={13} className="text-good" aria-hidden /> Backup before every update
              </span>
              <span className="inline-flex items-center gap-1.5">
                <Clock size={13} aria-hidden /> Online check takes up to a minute
              </span>
            </div>
          </div>
        </div>
      </GlassCard>

      {error && (
        <p role="alert" className="rounded-[var(--r-md)] px-4 py-3 text-[12.5px] text-bad" style={{ background: 'rgb(var(--bad-rgb) / 0.08)' }}>
          {error}
        </p>
      )}
      {report?.offerError && <p className="text-[12px] text-muted">Windows Update said: {report.offerError}</p>}

      <MakerUpdates updates={newer} onIgnore={(id) => void setIgnored(id, true)} />

      <HardwareOverview items={allItems} />

      {allItems.length > 0 && (
        <GlassCard
          title={!report ? 'All devices' : updates > 0 ? `${updates} update${updates === 1 ? '' : 's'} ready` : 'All devices'}
          subtitle={
            !report
              ? 'Every device in this PC and the driver it uses. Scan to check each one for updates.'
              : updates > 0
                ? 'Each driver is backed up before it is replaced, so you can roll back from History.'
                : unchecked
                  ? 'Every device in this PC and the driver it uses. Updates were not checked.'
                  : 'Every device in this PC, the driver it uses and whether an update is available.'
          }
          actions={
            updates > 0 ? (
              <div className="flex flex-wrap items-center gap-3">
                <div className="flex items-center gap-2 text-[12px] text-muted">
                  <Switch checked={restorePoint} onChange={() => setRestorePoint((value) => !value)} label="Create a restore point first" />
                  Restore point
                </div>
                <Button variant="primary" icon={Download} loading={phase === 'installing'} disabled={elevated === false || phase !== 'idle'} onClick={() => setConfirm(allOffers)}>
                  Update all
                </Button>
              </div>
            ) : undefined
          }
        >
          <div className="mb-3 flex flex-wrap items-center gap-2">
            <SegmentedControl options={FILTERS} value={filter} onChange={setFilter} label="Show drivers" size="sm" />
            <div className="flex flex-wrap gap-1.5">
              <CategoryChip active={category === 'all'} onClick={() => setCategory('all')} label="All" count={groupItems(shownItems).length} />
              {categories.map(({ key, count }) => (
                <CategoryChip key={key} active={category === key} onClick={() => setCategory(key)} label={CATEGORY_META[key].label} count={count} />
              ))}
            </div>
            {virtualCount > 0 && (
              <div className="ml-auto flex items-center gap-2 text-[12px] text-muted">
                <Switch checked={showVirtual} onChange={() => setShowVirtual((value) => !value)} label="Show virtual devices" />
                Virtual devices ({virtualCount})
              </div>
            )}
          </div>

          {visible.length === 0 ? (
            <EmptyState
              icon={CheckCircle2}
              title={filter === 'attention' ? 'Nothing needs attention' : 'No drivers here'}
              description={nothingHere}
            />
          ) : (
            <DeviceBento
              items={visible}
              renderRow={({ item, count }) => (
                <DriverRow
                  key={item.device.deviceId}
                  item={item}
                  count={count}
                  compact
                  canInstall={elevated !== false}
                  busy={phase !== 'idle'}
                  onUpdate={() => item.offer && setConfirm([item.offer])}
                  onIgnore={(ignore) => item.offer && void setIgnored(item.offer.updateId, ignore)}
                />
              )}
            />
          )}

          {report && report.unmatchedOffers.length > 0 && filter !== 'upToDate' && (
            <div className="mt-5">
              <p className="label-caps mb-2">Other updates from Windows Update</p>
              <ul className="flex flex-col gap-2">
                {report.unmatchedOffers.map((offer) => (
                  <li key={offer.updateId} className="flex flex-wrap items-center gap-3 rounded-[var(--r-md)] px-3.5 py-3" style={{ background: 'var(--surface-sunken)' }}>
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-[13px] font-semibold text-text">{offer.title}</p>
                      <p className="truncate text-[11.5px] text-muted">{offer.provider || offer.manufacturer}</p>
                    </div>
                    <Badge tone="warn">Update available</Badge>
                    <Button size="sm" variant="primary" icon={Download} disabled={elevated === false || phase !== 'idle'} onClick={() => setConfirm([offer])}>
                      Update
                    </Button>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </GlassCard>
      )}

      <ConfirmDialog
        open={confirm !== null}
        title={confirm && confirm.length === 1 ? 'Update this driver?' : `Update ${confirm?.length ?? 0} drivers?`}
        body={
          <div className="flex flex-col gap-2">
            <p>
              {restorePoint && 'A System Restore point is created first.'}{' '}
              {confirm && confirm.length > 1 ? 'The current drivers are backed up and the updates are installed by Windows.' : 'The current driver is backed up and the update is installed by Windows.'}{' '}
              Devices may flicker or reconnect briefly.
            </p>
            <ul className={cn('max-h-40 overflow-auto text-[12px]', confirm && confirm.length > 4 && 'pr-1')}>
              {confirm?.map((offer) => (
                <li key={offer.updateId} className="truncate">
                  • {offer.title}
                </li>
              ))}
            </ul>
          </div>
        }
        confirmLabel="Update"
        busy={phase === 'installing'}
        onCancel={() => setConfirm(null)}
        onConfirm={() => confirm && void runInstall(confirm)}
      />
    </div>
  );
}

function CategoryChip({ active, onClick, label, count }: { active: boolean; onClick: () => void; label: string; count: number }) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-pressed={active}
      className={cn(
        'rounded-full border px-2.5 py-1 text-[11.5px] font-medium transition-colors',
        active ? 'border-transparent bg-accent text-[var(--on-accent)]' : 'border-border text-muted hover:bg-[var(--hover)] hover:text-text',
      )}
    >
      {label} <span className={cn('tabular', active ? 'opacity-80' : 'text-faint')}>{count}</span>
    </button>
  );
}
