import { ChevronDown, Download, EyeOff, ExternalLink, Eye, ShieldCheck } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { useState } from 'react';
import { cn } from '../../lib/cn';
import { formatBytes } from '../../lib/format';
import { springSoft } from '../../lib/motion';
import type { ScanItem } from '../../types/drivers';
import { Button } from '../ui/Button';
import { Badge } from '../ui/Display';
import { CATEGORY_META, STATUS_META, vendorDriverUrl, vendorOf } from './meta';

/** One device: current driver, offered driver, actions and details. */
export function DriverRow({
  item,
  count = 1,
  canInstall,
  busy,
  onUpdate,
  onIgnore,
  compact = false,
}: {
  item: ScanItem;
  /** Narrow bento tiles: the name may wrap and the status sits under it. */
  compact?: boolean;
  /** Identical devices folded into this row (e.g. CPU threads). */
  count?: number;
  canInstall: boolean;
  busy: boolean;
  onUpdate: () => void;
  onIgnore: (ignore: boolean) => void;
}) {
  const [open, setOpen] = useState(false);
  const { device, offer, status } = item;
  const Icon = CATEGORY_META[device.category].icon;
  const meta = STATUS_META[status];
  const vendor = device.category === 'display' ? vendorDriverUrl(device.name, device.manufacturer) : null;
  const brand = vendorOf(device);

  return (
    <li className="overflow-hidden rounded-[var(--r-md)] transition-colors" style={{ background: 'var(--surface-sunken)' }}>
      <div className={cn('flex items-center gap-3 px-3.5 py-3', !compact && 'flex-wrap')}>
        <span className="grid h-9 w-9 shrink-0 place-items-center rounded-[10px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.1)' }}>
          <Icon size={17} aria-hidden />
        </span>
        <div className="min-w-0 flex-1">
          <p className="flex min-w-0 items-center gap-2 text-[13px] font-semibold text-text">
            <span className={compact ? 'line-clamp-2 break-words' : 'truncate'} title={device.name}>
              {device.name}
            </span>
            {count > 1 && <span className="shrink-0 text-[11.5px] font-medium text-faint">×{count}</span>}
            {brand && (
              <span className="shrink-0 rounded-full px-1.5 py-px text-[9.5px] font-semibold uppercase tracking-wide text-muted" style={{ background: 'var(--surface-2)', border: '1px solid var(--glass-border)' }}>
                {brand}
              </span>
            )}
            {device.isVirtual && <span className="shrink-0 text-[10.5px] font-medium text-faint">Virtual</span>}
          </p>
          <p className="truncate text-[11.5px] text-muted">
            {device.provider || device.manufacturer || CATEGORY_META[device.category].label}
            {device.version && ` · ${device.version}`}
            {device.date && ` · ${device.date}`}
          </p>
          {compact && (
            <div className="mt-1.5 flex flex-wrap items-center gap-2">
              <Badge tone={item.ignored ? 'neutral' : meta.tone}>{item.ignored ? 'Ignored' : meta.label}</Badge>
              {offer && !item.ignored && <span className="tabular text-[11px] text-muted">→ {offer.version ?? 'new version'}</span>}
            </div>
          )}
        </div>
        {offer && !item.ignored && !compact && (
          <div className="hidden text-right sm:block">
            <p className="text-[11px] text-faint">Available</p>
            <p className="tabular text-[12px] font-medium text-text">
              {offer.version ?? 'New version'}
              {offer.date && <span className="text-muted"> · {offer.date}</span>}
            </p>
          </div>
        )}
        {!compact && <Badge tone={item.ignored ? 'neutral' : meta.tone}>{item.ignored ? 'Ignored' : meta.label}</Badge>}
        {offer && !item.ignored && (
          <Button size="sm" variant="primary" icon={Download} disabled={!canInstall || busy} onClick={onUpdate}>
            Update
          </Button>
        )}
        <button
          type="button"
          onClick={() => setOpen((value) => !value)}
          aria-expanded={open}
          aria-label={open ? 'Hide details' : 'Show details'}
          className="grid h-8 w-8 place-items-center rounded-full text-faint transition-colors hover:bg-[var(--hover)] hover:text-text"
        >
          <motion.span animate={{ rotate: open ? 180 : 0 }} transition={springSoft}>
            <ChevronDown size={15} aria-hidden />
          </motion.span>
        </button>
      </div>
      <AnimatePresence initial={false}>
        {open && (
          <motion.div
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: 'auto', opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            transition={springSoft}
            className="overflow-hidden"
          >
            <div className="grid gap-x-6 gap-y-2 border-t border-border px-3.5 py-3 text-[12px] sm:grid-cols-2">
              <Detail label="Device class" value={device.class || '–'} />
              <Detail label="Driver package" value={device.inf || '–'} />
              <Detail label="Signed by" value={device.signer || (device.signed ? 'Signed' : 'Not signed')} />
              <Detail label="Hardware ID" value={device.hardwareIds[0] ?? '–'} mono />
              {device.problem && <Detail label="Status" value={device.problem} />}
              {offer && (
                <>
                  <Detail label="Update" value={offer.title} />
                  <Detail label="Published by" value={offer.provider || offer.manufacturer || 'Microsoft Update'} />
                  {offer.sizeBytes !== null && <Detail label="Download size" value={formatBytes(offer.sizeBytes)} />}
                </>
              )}
              <div className={cn('flex flex-wrap items-center gap-2 sm:col-span-2', !offer && !vendor && 'hidden')}>
                {offer && (
                  <span className="inline-flex items-center gap-1 text-[11.5px] text-muted">
                    <ShieldCheck size={13} className="text-good" aria-hidden /> Microsoft-signed (WHQL) package from Windows Update
                  </span>
                )}
                <span className="flex-1" />
                {offer && (
                  <Button size="sm" variant="ghost" icon={item.ignored ? Eye : EyeOff} onClick={() => onIgnore(!item.ignored)}>
                    {item.ignored ? 'Stop ignoring' : 'Ignore this update'}
                  </Button>
                )}
                {vendor && (
                  <a href={vendor} target="_blank" rel="noreferrer" className="btn btn-ghost btn-sm">
                    <ExternalLink size={13} aria-hidden /> Vendor drivers
                  </a>
                )}
              </div>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </li>
  );
}

function Detail({ label, value, mono }: { label: string; value: string; mono?: boolean }) {
  return (
    <div className="min-w-0">
      <p className="text-[11px] text-faint">{label}</p>
      <p className={cn('break-words text-text', mono && 'font-mono text-[11px]')}>{value}</p>
    </div>
  );
}
