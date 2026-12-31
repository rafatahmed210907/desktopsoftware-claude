import { ExternalLink } from 'lucide-react';
import { useEffect } from 'react';
import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { openPath } from '../../lib/links';
import { useControlLevel } from '../../stores/controlLevel';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { ViewId } from '../../types/models';
import type { WidgetOptions } from '../../types/widgets';
import { Button } from '../ui/Button';
import { Skeleton } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { BarEditor } from './BarEditor';
import { DesktopPreview } from './DesktopPreview';
import { NotchPreview } from './NotchPreview';
import { useRendering } from './rendering';
import { SettingRow } from './SettingRow';
import { SETTING_PAGES } from './settings';
import type { SettingGroup } from './settings';
import { Note, WidgetsFrame } from './WidgetsFrame';
import { WidgetTile } from './WidgetTile';

function GroupCard({ group, options, blocked = false, className }: { group: SettingGroup; options: WidgetOptions; blocked?: boolean; className?: string }) {
  return (
    <GlassCard title={group.title} {...(group.hint ? { subtitle: group.hint } : {})} className={cn(className)}>
      {/* Across the whole page a switch would stand far from its text, so there are two columns then. */}
      <div className={group.wide ? 'grid grid-cols-1 gap-x-12 xl:grid-cols-2' : 'flex flex-col'}>
        {group.settings.map((setting, index) => (
          <div key={setting.title} className={cn('border-[var(--border)]', index > 0 && 'border-t', group.wide && index === 1 && !setting.wide && 'xl:border-t-0', group.wide && setting.wide && 'xl:col-span-2')}>
            <SettingRow setting={setting} options={options} blocked={blocked} />
          </div>
        ))}
      </div>
    </GlassCard>
  );
}

/** Why no window can have glass now, whatever is chosen; null when all is well. */
function useGlassBlock(options: WidgetOptions): { text: string; fix?: ReactNode } | null {
  const support = useWidgetsStore((s) => s.status?.support);
  const transparency = useWidgetsStore((s) => s.status?.transparency ?? true);
  const apply = useWidgetsStore((s) => s.apply);
  if (support === 'windows10') return { text: 'Glass behind other windows needs Windows 11.' };
  if (!transparency) {
    return {
      text: 'Transparency effects are off in Windows, so nothing can have glass. Your choices here are kept.',
      fix: <Button size="sm" icon={ExternalLink} onClick={() => openPath('ms-settings:personalization-colors')}>Colours in Windows</Button>,
    };
  }
  if (options.glass !== 'solid') return null;
  return {
    text: 'The widgets have no glass now, so windows can’t have any either. Your choices here are kept.',
    fix: <Button size="sm" onClick={() => apply({ glass: 'wallpaper' })}>Use glass</Button>,
  };
}

function HomePreview({ options }: { options: WidgetOptions }) {
  const { rendering } = useRendering(options);
  return rendering ? <WidgetTile view="home" rendering={rendering} options={options} /> : <Skeleton className="aspect-square w-full" />;
}

/** What the page changes, as it looks: across the page, or beside the options. */
const PREVIEWS: Partial<Record<ViewId, { beside: boolean; show: (options: WidgetOptions) => ReactNode }>> = {
  widgetLook: { beside: true, show: (options) => <DesktopPreview options={options} /> },
  widgetPanels: { beside: true, show: (options) => <HomePreview options={options} /> },
  widgetNotch: { beside: true, show: (options) => <NotchPreview options={options} /> },
};

function Page({ view, options }: { view: ViewId; options: WidgetOptions }) {
  const running = useWidgetsStore((s) => s.status?.running ?? false);
  const glassBlock = useGlassBlock(options);
  const block = view === 'widgetWindows' ? glassBlock : null;
  const groups = SETTING_PAGES.find((page) => page.view === view)?.groups ?? [];
  const preview = PREVIEWS[view];
  const picture = view === 'widgetBar' ? <BarEditor options={options} /> : preview && (
    <GlassCard padded={false} className={cn('p-2.5', preview.beside && 'xl:sticky xl:top-[60px] xl:col-span-5')}>
      {preview.show(options)}
      <p className="px-2 pb-0.5 pt-2 text-[11.5px] text-muted">{running ? 'Your desktop changes right away, too.' : 'Used when you turn the widgets on.'}</p>
    </GlassCard>
  );
  const card = (group: SettingGroup) => <GroupCard key={group.title} group={group} options={options} blocked={block !== null} className="break-inside-avoid" />;
  return (
    <>
      {preview?.beside ? (
        <div className="grid grid-cols-1 items-start gap-4 xl:grid-cols-12">
          <div className="flex flex-col gap-4 xl:col-span-7">{groups.map(card)}</div>
          {picture}
        </div>
      ) : (
        <>
          {picture}
          {block && (
            <Note tone="warn">
              <span className="flex flex-wrap items-center justify-between gap-3">{block.text}{block.fix}</span>
            </Note>
          )}
          {groups.filter(({ wide }) => wide).map(card)}
          {/* Two columns without gaps, whatever the cards are as tall as. */}
          <div className="gap-4 lg:columns-2 [&>*]:mb-4 [&>*:last-child]:mb-0">{groups.filter(({ wide }) => !wide).map(card)}</div>
        </>
      )}
    </>
  );
}

function SettingsPage({ view }: { view: ViewId }) {
  const setLevel = useControlLevel((s) => s.setLevel);
  // The search and Back also lead here: then these pages belong in the sidebar.
  useEffect(() => setLevel('advanced'), [setLevel]);
  return <WidgetsFrame>{(options) => <Page view={view} options={options} />}</WidgetsFrame>;
}

export const WidgetBarPage = () => <SettingsPage view="widgetBar" />;
export const WidgetLookPage = () => <SettingsPage view="widgetLook" />;
export const WidgetWindowsPage = () => <SettingsPage view="widgetWindows" />;
export const WidgetDesktopPage = () => <SettingsPage view="widgetDesktop" />;
export const WidgetNotchPage = () => <SettingsPage view="widgetNotch" />;
export const WidgetPanelsPage = () => <SettingsPage view="widgetPanels" />;
export const WidgetAlertsPage = () => <SettingsPage view="widgetAlerts" />;
export const WidgetKeysPage = () => <SettingsPage view="widgetKeys" />;
export const WidgetAccountsPage = () => <SettingsPage view="widgetAccounts" />;
