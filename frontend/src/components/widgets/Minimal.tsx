import { Check } from 'lucide-react';
import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { ViewId } from '../../types/models';
import type { WidgetOptions } from '../../types/widgets';
import { GlassCard } from '../ui/GlassCard';
import { onRadioKeys } from '../ui/radioKeys';
import { SegmentedControl } from '../ui/SegmentedControl';
import { Switch } from '../ui/Switch';
import { BAR_PARTS, ISLANDS } from './catalog';
import { IdleOverlays } from './IdleOverlays';
import { GLASS_SCOPES, NOTE_PLACES, presetOf, styleHint, STYLES, takeAll, takeover } from './presets';
import type { Preset } from './presets';
import { ScreenPicker } from './ScreenPicker';
import { SettingControl } from './SettingRow';
import { settingsOf } from './settings';
import { useIslandSwitch } from './useIslandSwitch';
import { useWallpaper } from './useWallpaper';

/** One big choice: what it is, what it does now, and its control below. */
function Pick({ title, hint, children, beside = false }: { title: string; hint?: string | undefined; children: ReactNode; beside?: boolean }) {
  return (
    <div className={cn('py-3.5 first:pt-0 last:pb-0', beside && 'flex items-center gap-4')}>
      <div className="min-w-0 flex-1">
        <p className="text-[13.5px] font-medium text-text">{title}</p>
        {hint && <p className="mt-0.5 text-[12px] leading-snug text-muted">{hint}</p>}
      </div>
      <div className={beside ? 'shrink-0' : 'mt-2.5'}>{children}</div>
    </div>
  );
}

const Stack = ({ children }: { children: ReactNode }) => <div className="flex flex-col divide-y divide-[var(--border)]">{children}</div>;

/** An option of Advanced control, with the same name and control. */
function Same({ view, title, options, hint, beside = false }: { view: ViewId; title: string; options: WidgetOptions; hint?: string; beside?: boolean }) {
  const setting = settingsOf(view).find((item) => item.title === title);
  if (!setting) return null;
  const { control, hints } = setting;
  const text = hint ?? ((control.kind === 'choice' && hints?.[String(options[control.key])]) || setting.hint);
  return (
    <Pick title={title} hint={text} beside={beside}>
      <SettingControl setting={setting} options={options} />
    </Pick>
  );
}

function PresetPick<Id extends string>({ title, presets, options }: { title: string; presets: Preset<Id>[]; options: WidgetOptions }) {
  const apply = useWidgetsStore((s) => s.apply);
  const chosen = presetOf(options, presets);
  const hint = presets.find(({ id }) => id === chosen)?.hint ?? 'Your own mix from Advanced control.';
  return (
    <Pick title={title} hint={hint}>
      <SegmentedControl label={title} options={presets.map(({ id, label }) => ({ value: id, label }))} value={chosen} onChange={(id) => apply(presets.find((preset) => preset.id === id)!.patch)} />
    </Pick>
  );
}

/** A little bar on your wallpaper, as this style makes it. */
function StylePicture({ patch }: { patch: Partial<WidgetOptions> }) {
  const { image, color } = useWallpaper();
  const solid = patch.glass === 'solid';
  return (
    <span
      className="relative flex h-[52px] w-full items-end justify-center overflow-hidden rounded-[10px] bg-cover bg-center pb-2"
      style={{ background: image ? undefined : (color ?? 'var(--mesh)'), backgroundImage: image ? `url("${image}")` : undefined }}
      aria-hidden
    >
      <span
        className="flex h-[20px] w-[72%] items-center justify-center gap-1 rounded-full"
        style={{
          background: `rgb(var(--widget-taskbar-rgb) / ${solid ? 1 : patch.tint})`,
          backdropFilter: solid ? undefined : 'blur(6px) saturate(1.3)',
          boxShadow: patch.shadow ? 'var(--elev-2)' : undefined,
          border: '1px solid var(--widget-taskbar-icon)',
        }}
      >
        {[0, 1, 2, 3].map((dot) => <span key={dot} className="h-[7px] w-[7px] rounded-[2px]" style={{ background: 'var(--widget-taskbar-icon)' }} />)}
      </span>
    </span>
  );
}

/** The whole look with one click. */
export function StylePicker({ options }: { options: WidgetOptions }) {
  const apply = useWidgetsStore((s) => s.apply);
  const windows10 = useWidgetsStore((s) => s.status?.support === 'windows10');
  const chosen = presetOf(options, STYLES);
  const stop = Math.max(0, STYLES.findIndex(({ id }) => id === chosen));
  return (
    <div>
      <p className="mb-2 text-[13.5px] font-medium text-text">Style{chosen === undefined && <span className="ml-2 text-[12px] font-normal text-muted">Your own mix</span>}</p>
      <div role="radiogroup" aria-label="Style" onKeyDown={onRadioKeys} className="grid grid-cols-2 gap-2.5 sm:grid-cols-4 lg:grid-cols-2 2xl:grid-cols-4">
        {STYLES.map((style, index) => {
          const { id, label, patch } = style;
          const on = id === chosen;
          return (
            <button
              key={id} type="button" role="radio" aria-checked={on} tabIndex={index === stop ? 0 : -1} onClick={() => apply(patch)}
              className={cn('flex min-w-0 flex-col gap-1.5 rounded-[14px] border p-1.5 pb-2.5 text-left transition-colors', on ? 'border-[var(--accent)]' : 'border-border hover:bg-[var(--hover)]')}
              style={{ background: on ? 'rgb(var(--accent-rgb) / 0.08)' : undefined }}
            >
              <StylePicture patch={patch} />
              <span className="flex items-center gap-1.5 px-1 text-[13px] font-semibold text-text">
                {label} {on && <Check size={13} className="text-accent" aria-hidden />}
              </span>
              <span className="px-1 text-[11.5px] leading-snug text-muted">{styleHint(style, windows10)}</span>
            </button>
          );
        })}
      </div>
    </div>
  );
}

/** Which widgets are on the bar, without their order. */
function IslandChips({ options }: { options: WidgetOptions }) {
  const { change, dialog } = useIslandSwitch(options);
  const set = useWidgetsStore((s) => s.set);
  const chips = [
    ...BAR_PARTS.map(({ option, label, hint, icon }) => ({ id: option as string, label, hint, icon, on: options[option], press: () => set(option, !options[option]) })),
    ...ISLANDS.filter(({ fixed }) => !fixed).map(({ id, label, hint, icon }) => ({ id, label, hint, icon, on: options.islands.includes(id), press: () => change(id) })),
  ];
  return (
    <>
      <div className="flex flex-wrap gap-1.5">
        {chips.map(({ id, label, hint, icon: Icon, on, press }) => {
          return (
            <button
              key={id} type="button" role="switch" aria-checked={on} aria-label={`Show ${label}`} title={hint} onClick={press}
              className={cn('inline-flex h-8 items-center gap-1.5 rounded-full border px-3 text-[12.5px] font-medium transition-colors', on ? 'border-[var(--accent)] text-text' : 'border-border text-muted hover:text-text')}
              style={{ background: on ? 'rgb(var(--accent-rgb) / 0.12)' : undefined }}
            >
              <Icon size={14} className={on ? 'text-accent' : undefined} aria-hidden /> {label}
            </button>
          );
        })}
      </div>
      {dialog}
    </>
  );
}

const TAKEN = {
  all: 'The Windows key, Alt + Tab and Win + V open the new ones.',
  none: 'Windows keeps its own.',
  some: 'Some are the new ones. Advanced control has a switch for each.',
};

const AWAY_HINTS = {
  off: 'A clock, your to-dos, a calendar and notes on your wallpaper. You arrange them in Advanced control, under Desktop.',
  always: 'On your wallpaper, behind all windows.',
  idle: 'They come by themselves while you do nothing, and vanish at the first movement of the mouse.',
};

/** The few choices most people make. Everything else stays as it is. */
export function MinimalControls({ options }: { options: WidgetOptions }) {
  const apply = useWidgetsStore((s) => s.apply);
  const several = useWidgetsStore((s) => (s.status?.screens.length ?? 0) > 1);
  const glass = useWidgetsStore((s) => s.status?.support !== 'windows10' && (s.status?.transparency ?? true));
  const taken = takeover(options);
  return (
    <div className="grid grid-cols-1 items-start gap-4 lg:grid-cols-2 2xl:grid-cols-3">
      <GlassCard title="Colour and size">
        <Stack>
          <Same view="widgetLook" title="Theme" options={options} />
          <Same view="widgetLook" title="Accent" options={options} hint="The colour of buttons and charts." />
          <Same view="widgetLook" title="Size of everything" options={options} />
          {glass && options.glass !== 'solid' && <PresetPick title="Glass behind other windows" presets={GLASS_SCOPES} options={options} />}
        </Stack>
      </GlassCard>
      <GlassCard title="Your bar">
        <Stack>
          <Pick title="On the bar" hint="Your apps are always there."><IslandChips options={options} /></Pick>
          <Same view="widgetBar" title="Place on the screen" options={options} beside />
          <Same view="widgetBar" title="Hide by itself" options={options} />
          <Same view="widgetBar" title="Download ring around your browser" options={options} hint="It fills with the download, then says 100%." beside />
          {several && <Pick title="Screens with the bar" hint="The other screens keep the Windows taskbar."><ScreenPicker options={options} /></Pick>}
        </Stack>
      </GlassCard>
      <GlassCard title="When you are away" subtitle="What comes and goes while nobody touches the mouse or a key.">
        <Stack>
          <Pick title="Widgets on your desktop" hint={AWAY_HINTS[options.desktopOn ? options.desktopShown : 'off']}>
            <SegmentedControl
              label="Widgets on your desktop" value={options.desktopOn ? options.desktopShown : 'off'} onChange={(when) => apply(when === 'off' ? { desktopOn: false } : { desktopOn: true, desktopShown: when })}
              options={[{ value: 'off', label: 'Off' }, { value: 'always', label: 'Always there' }, { value: 'idle', label: 'Only when idle' }]}
            />
          </Pick>
          <Same view="widgetDesktop" title="Icons of Windows on your desktop" options={options} hint="Hidden ones come back exactly where they were." />
          <Same view="widgetDesktop" title="Blur the background" options={options} hint="Widgets and bar stand out, also over open windows. Not during videos and games." beside />
          <Same view="widgetDesktop" title="Lyrics of the song" options={options} hint="In large letters while music plays. They come from lrclib.net, which gets title and artist." beside />
          <div className="py-3.5"><IdleOverlays /></div>
          <Same view="widgetDesktop" title="Idle after" options={options} hint="One time for all of these." beside />
        </Stack>
      </GlassCard>
      <GlassCard title="Every day">
        <Stack>
          <Pick title="New Start, Alt + Tab and Win + V" hint={TAKEN[taken]} beside>
            <Switch label="New Start, Alt + Tab and Win + V" checked={taken !== 'none'} onChange={() => apply(takeAll(taken === 'none'))} />
          </Pick>
          <Same view="widgetNotch" title="Motion island" options={options} hint="Music, calls, downloads, messages and batteries at the edge of the screen, only while they go on." beside />
          <Same view="widgetKeys" title="Step aside for games" options={options} beside />
          <PresetPick title="Notifications" presets={NOTE_PLACES} options={options} />
          <Same view="widgetAccounts" title="Time format" options={options} hint="16:29 or 4:29 PM. Automatic is as in Windows." />
          <Same view="widgetAccounts" title="Town" options={options} hint="For the weather on the bar. What you type is sent to Open-Meteo to find it." />
        </Stack>
      </GlassCard>
    </div>
  );
}
