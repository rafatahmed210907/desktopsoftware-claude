import { RotateCcw } from 'lucide-react';
import type { ReactNode } from 'react';
import type { DebloatItem } from '../../types/maintenance';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';
import { STATE_META, type DebloatStatus } from './status';

function Group({ title, color, hint, children }: { title: string; color: string; hint: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-1">
      <h3 className="flex items-center gap-2 text-[13px] font-semibold text-text">
        <span className="h-2.5 w-2.5 rounded-[3px]" style={{ background: color }} aria-hidden />
        {title}
      </h3>
      <p className="text-[11.5px] text-muted">{hint}</p>
      <ul className="mt-1 flex flex-col divide-y divide-[var(--border)]">{children}</ul>
    </section>
  );
}

/** Everything Debloat has changed, grouped, with Revert where it's possible. */
export function ChangesDialog({
  open,
  onClose,
  status,
  items,
  reverting,
  onRevert,
}: {
  open: boolean;
  onClose: () => void;
  status: DebloatStatus | null;
  items: DebloatItem[];
  reverting: string | null;
  onRevert: (item: DebloatItem) => void;
}) {
  const byId = new Map(items.map((item) => [item.id, item]));
  const pick = (ids: string[] | undefined) => (ids ?? []).map((id) => byId.get(id)).filter((item): item is DebloatItem => Boolean(item));
  const applied = pick(status?.revertible);
  const removed = pick(status?.removed);
  const elsewhere = pick(status?.active.filter((id) => !status.revertible.includes(id)));
  const failed = (status?.failed ?? []).map((failure) => ({ item: byId.get(failure.id), detail: failure.detail })).filter((entry) => entry.item);
  const empty = applied.length + removed.length + failed.length + elsewhere.length === 0;

  const row = (item: DebloatItem, side: ReactNode) => (
    <li key={item.id} className="flex items-center justify-between gap-3 py-2">
      <span className="min-w-0">
        <span className="block truncate text-[12.5px] font-medium text-text">{item.name}</span>
        <span className="block truncate text-[11px] text-faint">{item.category}</span>
      </span>
      {side}
    </li>
  );

  return (
    <Dialog open={open} onClose={onClose} width="lg" title="Changes on this PC" description="What Debloat changed, and what was already set.">
      <div className="flex max-h-[60vh] flex-col gap-5 overflow-y-auto pr-1">
        {empty && <p className="py-6 text-center text-[13px] text-muted">Nothing has been changed yet.</p>}
        {applied.length > 0 && (
          <Group title={`Applied by this app (${applied.length})`} color={STATE_META.active.color} hint="Backed up first, so each one can be reverted exactly.">
            {applied.map((item) =>
              row(
                item,
                <Button size="sm" variant="ghost" icon={RotateCcw} loading={reverting === item.id} onClick={() => onRevert(item)}>
                  Revert
                </Button>,
              ),
            )}
          </Group>
        )}
        {removed.length > 0 && (
          <Group title={`Apps removed (${removed.length})`} color={STATE_META.removed.color} hint="Reinstall them from the Microsoft Store if you want them back.">
            {removed.map((item) => row(item, null))}
          </Group>
        )}
        {failed.length > 0 && (
          <Group title={`Failed (${failed.length})`} color={STATE_META.failed.color} hint="The last attempt didn't go through. Nothing was changed for these.">
            {failed.map(({ item, detail }) => item && row(item, <span className="max-w-[45%] text-right text-[11.5px] text-bad">{detail}</span>))}
          </Group>
        )}
        {elsewhere.length > 0 && (
          <Group title={`Already set on this PC (${elsewhere.length})`} color={STATE_META.active.color} hint="Set by Windows, an admin or another tool, so there's no backup to revert to here.">
            {elsewhere.map((item) => row(item, null))}
          </Group>
        )}
      </div>
    </Dialog>
  );
}
