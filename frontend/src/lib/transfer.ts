import type { PowerPlan } from '../stores/insightsStore';
import type { DebloatItem } from '../types/maintenance';
import type { DeskItem, WidgetOptions } from '../types/widgets';
import { PERSONAL } from '../components/widgets/settings';
import { same } from './same';

/** The settings that go to another PC, as they are in the file. */
export interface Transfer {
  kind: 'desktop-utility-settings';
  format: 1;
  app: string;
  savedAt: string;
  tweaks?: string[];
  widgets?: Partial<WidgetOptions>;
  powerPlan?: { guid: string; name: string };
}

/** These hold what somebody wrote or files of this PC. They are not for a file that may be passed on. */
const OWN_CARDS: DeskItem['kind'][] = ['note', 'picture', 'folder'];
const isOwn = (item: DeskItem) => OWN_CARDS.includes(item.kind);
const isPath = (value: unknown) => typeof value === 'string' && /^[a-z]:\\|^\\\\/i.test(value);

/** Widget settings without names, accounts, calendars, screens and files of this PC. */
export function portable(options: WidgetOptions): Partial<WidgetOptions> {
  const kept = Object.entries(options).filter(([key, value]) => !(PERSONAL as string[]).includes(key) && !isPath(value));
  const out = Object.fromEntries(kept) as Partial<WidgetOptions>;
  // A card belongs to a screen by a key other PCs don't know; without one it goes to the main screen.
  if (out.desktopItems) out.desktopItems = out.desktopItems.filter((item) => !isOwn(item)).map((item) => ({ ...item, screen: '' }));
  return out;
}

export interface Preview {
  /** Tweaks that would be applied, those that are on already, and how many this Windows doesn't have. */
  tweaks: DebloatItem[];
  already: number;
  unknown: number;
  /** Widget settings that differ from those here. */
  widgets: Partial<WidgetOptions>;
  /** The power plan of the file if this PC has it and doesn't use it. */
  plan: PowerPlan | null;
  /** The name of a plan this PC doesn't have. */
  planMissing: string | null;
}

/** Whether this is a file of the app. Everything in it is looked at again before it is used. */
export function readTransfer(content: unknown): Transfer | null {
  const file = content as Partial<Transfer> | null;
  if (typeof file !== 'object' || file === null || file.kind !== 'desktop-utility-settings' || file.format !== 1) return null;
  const object = (value: unknown): value is object => typeof value === 'object' && value !== null && !Array.isArray(value);
  const plan = file.powerPlan;
  return {
    kind: file.kind,
    format: 1,
    app: String(file.app ?? ''),
    savedAt: String(file.savedAt ?? ''),
    ...(Array.isArray(file.tweaks) ? { tweaks: file.tweaks.filter((id) => typeof id === 'string') } : {}),
    ...(object(file.widgets) ? { widgets: file.widgets } : {}),
    ...(object(plan) && typeof plan.guid === 'string' && typeof plan.name === 'string' ? { powerPlan: { guid: plan.guid, name: plan.name } } : {}),
  };
}

export interface Here {
  items: DebloatItem[];
  active: string[];
  widgets: WidgetOptions | null;
  plans: PowerPlan[];
}

/** What the file would change on this PC. */
export function compare(file: Transfer, here: Here): Preview {
  const known = (file.tweaks ?? []).flatMap((id) => here.items.find((item) => item.id === id && item.kind !== 'appx') ?? []);
  const tweaks = known.filter((item) => !here.active.includes(item.id));
  const widgets: Record<string, unknown> = {};
  if (here.widgets && file.widgets) {
    const now = here.widgets as unknown as Record<string, unknown>;
    for (const [key, value] of Object.entries(portable(file.widgets as WidgetOptions))) {
      if (!(key in now) || typeof value !== typeof now[key] || Array.isArray(value) !== Array.isArray(now[key])) continue;
      // The notes and pictures of this PC stay.
      const next = key === 'desktopItems' ? [...(value as DeskItem[]), ...here.widgets.desktopItems.filter(isOwn)] : value;
      if (!same(next, now[key])) widgets[key] = next;
    }
  }
  const wanted = file.powerPlan;
  const plan = wanted ? here.plans.find(({ guid }) => guid === wanted.guid) ?? here.plans.find(({ name }) => name === wanted.name) ?? null : null;
  return {
    tweaks,
    already: known.length - tweaks.length,
    unknown: (file.tweaks ?? []).length - known.length,
    widgets: widgets as Partial<WidgetOptions>,
    plan: plan && !plan.active ? plan : null,
    planMissing: wanted && !plan ? wanted.name : null,
  };
}
