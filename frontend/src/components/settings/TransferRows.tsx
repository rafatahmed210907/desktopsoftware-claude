import { Download, Upload } from 'lucide-react';
import { useState } from 'react';
import type { ReactNode } from 'react';
import { version as appVersion } from '../../../package.json';
import { invoke } from '../../lib/bridge';
import { invalidate } from '../../lib/cache';
import { STORE } from '../../lib/edition';
import { messageOf } from '../../lib/errors';
import { compare, portable, readTransfer, type Here, type Preview, type Transfer } from '../../lib/transfer';
import type { PowerPlan } from '../../stores/insightsStore';
import { notify } from '../../stores/notificationStore';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { DebloatItem, DebloatPlan, DebloatReport } from '../../types/maintenance';
import type { WidgetStatus } from '../../types/widgets';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';

type Part = 'tweaks' | 'widgets' | 'plan';

/** What this PC has now. What can't be read is left out, not guessed. */
async function here(): Promise<Here & { chosen: string[]; elevated: boolean }> {
  const ask = <T,>(command: string, otherwise: T) => invoke<T>(command).then((value) => value ?? otherwise).catch(() => otherwise);
  const [items, tweaks, widgets, plans, elevated] = await Promise.all([
    STORE ? [] : ask<DebloatItem[]>('debloat_list', []),
    STORE ? null : ask<{ active: string[]; revertible: string[] } | null>('debloat_status', null),
    ask<WidgetStatus | null>('widgets_status', null),
    ask<PowerPlan[]>('power_plans_list', []),
    ask<boolean>('app_is_elevated', false),
  ]);
  const active = tweaks?.active ?? [];
  // Chosen here: this app has changed them, and they still are in effect.
  return { items, active, chosen: active.filter((id) => tweaks?.revertible.includes(id)), widgets: widgets?.options ?? null, plans, elevated };
}

function Choice({ checked, disabled, title, children, onChange }: { checked: boolean; disabled: boolean; title: string; children: ReactNode; onChange: () => void }) {
  return (
    <label className="flex items-start gap-2.5 rounded-[var(--r-sm)] p-2.5" style={{ background: 'var(--surface-sunken)' }}>
      <input type="checkbox" className="mt-0.5" checked={checked && !disabled} disabled={disabled} onChange={onChange} />
      <span className="min-w-0">
        <span className="block text-[12.5px] font-medium text-text">{title}</span>
        <span className="block text-[12px] text-muted">{children}</span>
      </span>
    </label>
  );
}

const count = (n: number, one: string) => `${n} ${one}${n === 1 ? '' : 's'}`;

/** Saves the settings to a file, and takes them over from one after showing what would change. */
export function TransferRows({ row: Row }: { row: (props: { title: string; description?: string; children: ReactNode }) => ReactNode }) {
  const [busy, setBusy] = useState(false);
  const [found, setFound] = useState<{ name: string; preview: Preview; elevated: boolean } | null>(null);
  const [parts, setParts] = useState<Record<Part, boolean>>({ tweaks: true, widgets: true, plan: true });

  const save = async () => {
    setBusy(true);
    try {
      const now = await here();
      const plan = now.plans.find(({ active }) => active);
      const file: Transfer = {
        kind: 'desktop-utility-settings', format: 1, app: appVersion, savedAt: new Date().toISOString(),
        ...(now.chosen.length > 0 ? { tweaks: now.chosen } : {}),
        ...(now.widgets ? { widgets: portable(now.widgets) } : {}),
        ...(plan ? { powerPlan: { guid: plan.guid, name: plan.name } } : {}),
      };
      const path = await invoke<string | null>('transfer_save', { name: 'Utility settings.json', content: file });
      if (path) notify('low', 'Settings saved', `${path}. Open it on the other PC with Import.`);
    } catch (error) {
      notify('high', 'Could not save the settings', messageOf(error));
    } finally {
      setBusy(false);
    }
  };
  const open = async () => {
    setBusy(true);
    try {
      const picked = await invoke<{ name: string; content: unknown } | null>('transfer_open');
      if (!picked) return;
      const file = readTransfer(picked.content);
      if (!file) throw new Error("This isn't a settings file of the app.");
      const now = await here();
      setParts({ tweaks: true, widgets: true, plan: true });
      setFound({ name: picked.name, preview: compare(file, now), elevated: now.elevated });
    } catch (error) {
      notify('high', 'Could not open the file', messageOf(error));
    } finally {
      setBusy(false);
    }
  };

  const preview = found?.preview;
  // Without administrator rights those would only fail.
  const possible = preview?.tweaks.filter(({ privilege }) => found?.elevated || privilege !== 'elevated') ?? [];
  const blocked = (preview?.tweaks.length ?? 0) - possible.length;
  const changes = Object.keys(preview?.widgets ?? {}).length;
  const does = { tweaks: parts.tweaks && possible.length > 0, widgets: parts.widgets && changes > 0, plan: parts.plan && preview?.plan != null };

  const apply = async () => {
    if (!preview) return;
    setBusy(true);
    const failed: string[] = [];
    const part = async (name: string, wanted: boolean, work: () => Promise<unknown>) => {
      if (!wanted) return;
      try {
        await work();
      } catch (error) {
        failed.push(`${name}: ${messageOf(error)}`);
      }
    };
    await part('Tweaks', does.tweaks, async () => {
      const plan = await invoke<DebloatPlan>('debloat_plan', { ids: possible.map(({ id }) => id) });
      const report = await invoke<DebloatReport>('debloat_apply', { planId: plan.planId });
      if (report.failedCount > 0) throw new Error(`${count(report.failedCount, 'change')} failed. The Debloat page says which.`);
    });
    // As one step of the widgets, which their pages can undo.
    await part('Widgets', does.widgets, async () => {
      if (!useWidgetsStore.getState().status) await useWidgetsStore.getState().refresh();
      useWidgetsStore.getState().apply(preview.widgets);
    });
    await part('Power plan', does.plan, async () => {
      await invoke('power_plan_set', { guid: preview.plan?.guid });
      invalidate('power_plans_list');
    });
    setBusy(false);
    setFound(null);
    if (failed.length > 0) notify('high', 'Not everything was taken over', failed.join(' '));
    else notify('low', 'Settings taken over', 'You can undo tweaks on the Debloat page and widget settings on their pages.');
  };

  return (
    <>
      <Row title="Export settings" description={STORE ? 'Widget settings and the power plan, in one file. Your name, accounts, calendars, notes and pictures are not in it' : 'The tweaks you chose, widget settings and the power plan, in one file. Your name, accounts, calendars, notes and pictures are not in it'}>
        <Button size="sm" variant="secondary" icon={Download} disabled={busy} onClick={() => void save()}>Export…</Button>
      </Row>
      <Row title="Import settings" description="Shows first what would change on this PC">
        <Button size="sm" variant="secondary" icon={Upload} disabled={busy} onClick={() => void open()}>Import…</Button>
      </Row>
      <Dialog
        open={found !== null}
        onClose={() => setFound(null)}
        busy={busy}
        title="Take over these settings?"
        description={found ? `From ${found.name}. Nothing has changed yet.` : undefined}
        footer={
          <>
            <Button variant="ghost" disabled={busy} onClick={() => setFound(null)}>Cancel</Button>
            <Button variant="primary" loading={busy} disabled={!does.tweaks && !does.widgets && !does.plan} onClick={() => void apply()}>Take over</Button>
          </>
        }
      >
        {preview && (
          <div className="flex max-h-[50vh] flex-col gap-2 overflow-auto">
            {!STORE && (
              <Choice title={`Tweaks: ${possible.length} to apply`} checked={parts.tweaks} disabled={possible.length === 0} onChange={() => setParts({ ...parts, tweaks: !parts.tweaks })}>
                {possible.map(({ name }) => name).join(', ')}
                {preview.already > 0 && ` ${count(preview.already, 'tweak')} already on.`}
                {preview.unknown > 0 && ` ${count(preview.unknown, 'tweak')} not for this version of Windows, left out.`}
                {blocked > 0 && ` ${count(blocked, 'tweak')} need${blocked === 1 ? 's' : ''} administrator rights: restart the app as administrator to include them.`}
              </Choice>
            )}
            <Choice title={`Widgets: ${count(changes, 'setting')} to change`} checked={parts.widgets} disabled={changes === 0} onChange={() => setParts({ ...parts, widgets: !parts.widgets })}>
              {changes === 0 ? 'They are the same here.' : 'Your notes, pictures and accounts on this PC stay.'}
            </Choice>
            <Choice title={preview.plan ? `Power plan: ${preview.plan.name}` : 'Power plan: nothing to change'} checked={parts.plan} disabled={!preview.plan} onChange={() => setParts({ ...parts, plan: !parts.plan })}>
              {preview.planMissing ? `This PC has no plan called ${preview.planMissing}.` : preview.plan ? 'Is switched on and kept active.' : 'It is the same here.'}
            </Choice>
          </div>
        )}
      </Dialog>
    </>
  );
}
