import { RotateCcw } from 'lucide-react';
import type { ReactNode } from 'react';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { HIGHLIGHTS } from '../../data/highlights';
import { Button, IconButton } from '../ui/Button';
import { NewSpot } from '../ui/NewMark';
import { SegmentedControl } from '../ui/SegmentedControl';
import { Switch } from '../ui/Switch';
import { AccentPicker } from './AccentPicker';
import { Activities, TryNotch } from './Activities';
import { BarColourPicker } from './BarColourPicker';
import { OpenBarEditor } from './BarEditor';
import { cleanCalendar, cleanGithub, cleanPath } from './catalog';
import { Language, ListControl, SearchBrowser, TextControl, TownControl } from './controls';
import { DownloadSources } from './DownloadSources';
import { BarSides } from './BarSides';
import { Gauges } from './Gauges';
import { QuickTiles } from './QuickTiles';
import { DeskEditor } from './DeskEditor';
import { GlassNamed, GlassOfWindowsApps, GlassPrograms } from './GlassWindows';
import { Combined } from './Combined';
import { IdleLyrics } from './IdleLyrics';
import { IdleOverlays } from './IdleOverlays';
import { OwnLoaders } from './OwnLoaders';
import { StartIconPicker } from './StartIconPicker';
import { Islands } from './Islands';
import { IdleScreenPicker, LockScreenPlace, ScreenPicker } from './ScreenPicker';
import { shownValue, toDefaults } from './settings';
import type { OwnControl, Setting } from './settings';
import { SwitcherStyles } from './SwitcherStyles';

const https = (text: string) => /^https:\/\/\S{5,}$/.test(text);

/** It belongs to Windows, not to the settings file of the widgets. */
export function AutostartSwitch() {
  const status = useWidgetsStore((s) => s.status);
  const busy = useWidgetsStore((s) => s.busy);
  const setAutostart = useWidgetsStore((s) => s.setAutostart);
  if (!status) return null;
  return <Switch label="Start with Windows" checked={status.startWithWindows} disabled={!status.available || busy !== null} onChange={() => void setAutostart(!status.startWithWindows)} />;
}

/** Only for the island. Who switches them on there wants them at all, so the switch under Panels comes along. */
function NotchLyrics({ options }: { options: WidgetOptions }) {
  const apply = useWidgetsStore((s) => s.apply);
  const on = options.lyrics && options.notchLyrics;
  return <Switch label="Lyrics in the island" checked={on} disabled={!options.notchOn} onChange={() => apply(on ? { notchLyrics: false } : { lyrics: true, notchLyrics: true })} />;
}

function Own({ id, options, disabled }: { id: OwnControl; options: WidgetOptions; disabled: boolean }): ReactNode {
  switch (id) {
    case 'searchBrowser': return <SearchBrowser value={options.searchBrowser} />;
    case 'accent': return <AccentPicker value={options.accent} />;
    case 'barColour': return <BarColourPicker value={options.barColour} />;
    case 'startIcon': return <StartIconPicker value={options.startIcon} />;
    case 'idleLyrics': return <IdleLyrics options={options} />;
    case 'language': return <Language value={options.language} />;
    case 'name': return <TextControl options={options} name="name" label="What to call you" placeholder="Name of your account" />;
    case 'font': return <TextControl options={options} name="font" label="Typeface" placeholder="Segoe UI" />;
    case 'github': return <TextControl options={options} name="github" label="GitHub user" placeholder="User name" clean={cleanGithub} />;
    case 'town': return <TownControl options={options} />;
    case 'calendars': return <ListControl options={options} name="calendars" label="Calendars" add={{ placeholder: 'https://…', valid: https, wrong: 'The address has to start with https:// or webcal://', clean: cleanCalendar }} />;
    case 'aiSources': return <ListControl options={options} name="aiSources" label="Other sources" add={{ placeholder: 'C:\\…\\limits.json', valid: (text) => https(text) || text.endsWith('.json'), wrong: 'It has to be a .json file or start with https://', clean: cleanPath }} />;
    case 'hiddenApps': return <ListControl options={options} name="hiddenApps" label="Hidden apps" />;
    case 'muted': return <ListControl options={options} name="muted" label="Muted programs" />;
    case 'screens': return <ScreenPicker options={options} />;
    case 'idleScreens': return <IdleScreenPicker options={options} />;
    case 'lockScreenPlace': return <LockScreenPlace />;
    case 'islands': return <Islands options={options} />;
    case 'forms': return <OpenBarEditor options={options} />;
    case 'groups': return <Combined options={options} />;
    case 'gauges': return <Gauges options={options} />;
    case 'barSides': return <BarSides options={options} />;
    case 'quickTiles': return <QuickTiles options={options} />;
    case 'notchLyrics': return <NotchLyrics options={options} />;
    case 'downloadSources': return <DownloadSources options={options} />;
    case 'desk': return <DeskEditor options={options} />;
    case 'glassNamed': return <GlassNamed options={options} disabled={disabled} />;
    case 'glassWindows': return <GlassOfWindowsApps options={options} disabled={disabled} />;
    case 'downloadsOwn': return <OwnLoaders options={options} disabled={disabled} />;
    case 'glassPrograms': return <GlassPrograms options={options} disabled={disabled} />;
    case 'autostart': return <AutostartSwitch />;
    case 'idleOverlays': return <IdleOverlays />;
    case 'activities': return <Activities options={options} />;
    case 'tryNotch': return <TryNotch />;
    case 'switcherStyle': return <SwitcherStyles options={options} />;
  }
}

/** The control of an option: a switch, a choice, a slider, or one of its own. */
export function SettingControl({ setting, options, disabled = false }: { setting: Setting; options: WidgetOptions; disabled?: boolean }) {
  const apply = useWidgetsStore((s) => s.apply);
  const { title, control } = setting;
  switch (control.kind) {
    case 'toggle': return <Switch label={title} checked={options[control.key]} disabled={disabled} onChange={() => apply({ [control.key]: !options[control.key] })} />;
    case 'choice': {
      const known = control.choices.some(([value]) => value === options[control.key]);
      const own = known ? [] : [{ value: options[control.key], label: String(options[control.key]) }];
      return <SegmentedControl label={title} options={[...control.choices.map(([value, label]) => ({ value, label })), ...own]} value={options[control.key]} onChange={(value) => !disabled && apply({ [control.key]: value })} />;
    }
    case 'slider': {
      const value = options[control.key];
      return (
        <label className="flex items-center gap-3">
          <input
            type="range" min={control.min} max={control.max} step={control.step} value={value} aria-label={title} aria-valuetext={shownValue(value, control)} disabled={disabled}
            onChange={(event) => apply({ [control.key]: Number(event.target.value) })} className="h-1.5 w-36 cursor-pointer accent-[var(--accent)]"
          />
          <span className="tabular w-12 text-right text-[12.5px] font-semibold text-text">{shownValue(value, control)}</span>
        </label>
      );
    }
    case 'own': return <Own id={control.id} options={options} disabled={disabled} />;
  }
}


/** Takes an option back to how it comes; there only once it was changed. */
export function BackToDefault({ setting, options }: { setting: Setting; options: WidgetOptions }) {
  const apply = useWidgetsStore((s) => s.apply);
  const patch = toDefaults(options, WIDGET_DEFAULTS, setting.keys);
  if (Object.keys(patch).length === 0) return null;
  return <IconButton icon={RotateCcw} label={`Back to default: ${setting.title}`} size={13} onClick={() => apply(patch)} />;
}

/**
 * One option: what it is, what it does now, and its control. `blocked`: it
 * can't be used now, and the page says why above all of them.
 */
export function SettingRow({ setting, options, blocked = false }: { setting: Setting; options: WidgetOptions; blocked?: boolean }) {
  const apply = useWidgetsStore((s) => s.apply);
  const { title, hint, hints, needs, wide, control } = setting;
  const missing = !blocked && needs && !needs.ok(options) ? needs : null;
  const off = blocked || missing !== null;
  const fix = missing?.fix;
  const text = missing ? missing.text : (control.kind === 'choice' && hints?.[String(options[control.key])]) || hint;
  // This one says it all in its card.
  const bare = control.kind === 'own' && control.id === 'islands';
  const body = (
    <div className={off ? 'pointer-events-none opacity-45' : undefined} inert={off}>
      <SettingControl setting={setting} options={options} disabled={off} />
    </div>
  );
  if (bare) return body;
  return (
    <NewSpot id={HIGHLIGHTS.find((item) => setting.keys.some((key) => key === item.id))?.id}>
    <div className="py-3">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <div className="min-w-[180px] flex-1">
          <p className="text-[13px] font-medium text-text">{title}</p>
          {text && <p className="max-w-[62ch] text-[11.5px] leading-snug text-muted">{text}</p>}
        </div>
        <span className="flex items-center gap-2">
          {fix && <Button size="sm" variant="secondary" onClick={() => apply(fix.patch)}>{fix.label}</Button>}
          <BackToDefault setting={setting} options={options} />
          {!wide && body}
        </span>
      </div>
      {wide && <div className="mt-2.5">{body}</div>}
    </div>
    </NewSpot>
  );
}
