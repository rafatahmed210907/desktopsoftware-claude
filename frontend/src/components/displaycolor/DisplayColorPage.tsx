import { language, told } from '../../lang/say';
import { Monitor as MonitorIcon, RotateCcw } from 'lucide-react';
import { useState } from 'react';
import { useSettingsStore } from '../../stores/settingsStore';
import { useUiStore } from '../../stores/uiStore';
import type { Grade, Monitor } from '../../types/displayColor';
import { Button } from '../ui/Button';
import { EmptyState, Skeleton } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { SegmentedControl } from '../ui/SegmentedControl';
import { Switch } from '../ui/Switch';
import { ConfirmKeep } from './ConfirmKeep';
import { SLIDERS } from './controls';
import type { SliderSpec } from './controls';
import { GradeSlider } from './GradeSlider';
import { NEUTRAL, sameGrade } from './grade';
import { MonitorPicker } from './MonitorPicker';
import { ALL, monitorName } from './monitors';
import { Presets } from './Presets';
import { Preview } from './Preview';
import { useDisplayColor } from './useDisplayColor';

type Channel = 'gamma' | 'gammaRed' | 'gammaGreen' | 'gammaBlue';

const CHANNELS: { value: Channel; label: string; tone?: string }[] = [
  { value: 'gamma', label: 'All' },
  { value: 'gammaRed', label: 'Red', tone: 'var(--bad)' },
  { value: 'gammaGreen', label: 'Green', tone: 'var(--good)' },
  { value: 'gammaBlue', label: 'Blue', tone: 'var(--cat-documents)' },
];

const GROUPS: SliderSpec['group'][] = ['Light', 'Colour', 'Colour balance', 'Shadows, midtones, highlights'];

/** The grading of the monitors picked above. */
export function DisplayColorPage() {
  const { state, error, draft, comparing, send, slide, commit, compare, load } = useDisplayColor();
  const [picked, setPicked] = useState<string | null>(null);
  const [channel, setChannel] = useState<Channel>('gamma');
  const startWithWindows = useSettingsStore((s) => s.settings?.startWithWindows);
  const navigate = useUiStore((s) => s.navigate);

  if (!state) {
    return error ? (
      <GlassCard>
        <EmptyState icon={MonitorIcon} title="The monitors couldn't be read" description={error} action={<Button onClick={load}>Try again</Button>} />
      </GlassCard>
    ) : (
      <div className="flex flex-col gap-4" role="status" aria-label="Reading the monitors">
        <Skeleton className="h-44 w-full" />
        <Skeleton className="h-96 w-full" />
      </div>
    );
  }
  const { monitors, presets, confirm } = state;
  if (monitors.length === 0) {
    return (
      <GlassCard>
        <EmptyState icon={MonitorIcon} title="No monitor found" description="Colours can be set for monitors connected to this PC. Remote sessions have none." action={<Button onClick={load}>Look again</Button>} />
      </GlassCard>
    );
  }

  const all = picked === ALL && monitors.length > 1;
  const one = monitors.find((m) => m.key === picked) ?? monitors.find((m) => m.primary) ?? monitors[0]!;
  const chosen: Monitor[] = all ? monitors : [one];
  const keys = chosen.map((m) => m.key);
  const lead = all ? monitors.find((m) => m.primary) ?? one : one;
  const draftHere = draft && keys.every((key) => draft.keys.includes(key));
  const grade = draftHere ? draft.grade : lead.grade;
  const on = chosen.some((m) => m.on) || Boolean(draftHere);
  const vibrance = chosen.find((m) => m.vibrance)?.vibrance ?? null;
  const hue = chosen.find((m) => m.hue)?.hue ?? null;
  const was = { vibrance: lead.vibrance?.was ?? 50, hue: lead.hue?.was ?? 0 };
  const differ = all && monitors.some((m) => !sameGrade(m.grade, monitors[0]!.grade));
  const problems = [...new Set([error, ...chosen.map((m) => m.error)].filter((text): text is string => Boolean(text)))];
  const hdr = chosen.filter((m) => m.advancedColor);
  const note = chosen.find((m) => m.driverNote)?.driverNote;

  const slider = (spec: SliderSpec) => {
    // The channel tabs choose which gamma the one slider sets.
    const key = spec.key === 'gamma' ? channel : spec.key;
    const level = key === 'vibrance' ? vibrance : key === 'hue' ? hue : null;
    const driver = key === 'vibrance' || key === 'hue';
    const value = grade[key] ?? level?.was ?? (key === 'vibrance' ? 50 : 0);
    const set = (next: number) => slide(keys, { ...grade, [key]: next });
    return (
      <GradeSlider
        key={key} title={spec.title} value={value} shown={spec.shown}
        min={level?.min ?? spec.min} max={level?.max ?? spec.max}
        neutral={key === 'vibrance' ? level?.default ?? 50 : key === 'hue' ? level?.default ?? 0 : NEUTRAL[key]!}
        tone={spec.key === 'gamma' ? CHANNELS.find((c) => c.value === channel)?.tone : undefined}
        disabled={driver && !level}
        note={driver && !level ? (key === 'vibrance' || vibrance ? note ?? 'Not offered for this monitor.' : undefined) : key === 'vibrance' ? 'The driver’s own is 50.' : undefined}
        reset={grade[key] !== NEUTRAL[key]}
        onSlide={set} onCommit={() => void commit()}
        onReset={() => {
          if (grade[key] !== NEUTRAL[key]) void commit({ keys, grade: { ...grade, [key]: NEUTRAL[key] } });
        }}
      />
    );
  };

  const apply = (to: string[], next: Grade) => void commit({ keys: to, grade: next });

  return (
    <div className="flex flex-col gap-4">
      <GlassCard
        title="Monitors"
        subtitle={all ? 'What you change goes to all of them.' : `Display ${one.number}: ${monitorName(one)}`}
        actions={
          <>
            <span className="text-[12.5px] font-medium text-text" aria-hidden>{on ? 'On' : 'Off'}</span>
            <Switch
              label={all ? 'Colours of all monitors' : `Colours of display ${one.number}`} checked={on}
              onChange={() => void send('display_color_enable', { keys, on: !on })}
            />
            <Button size="sm" variant="ghost" icon={RotateCcw} onClick={() => void send('display_color_reset', { keys })}>Reset</Button>
          </>
        }
      >
        <MonitorPicker monitors={monitors} selected={all ? ALL : one.key} onSelect={setPicked} />
        {differ && <p className="mt-3 text-[12px] text-muted">The monitors are set differently. Shown are the settings of the main one; a change gives all of them the same.</p>}
      </GlassCard>

      {problems.map((text) => (
        <div key={text} role="alert" className="callout callout-bad text-[13px] text-text">{text}</div>
      ))}
      {hdr.length > 0 && (
        <div role="status" className="callout callout-warn text-[13px] text-text">
          {hdr.map((m) => `Display ${m.number}`).join(' and ')} {hdr.length === 1 ? 'uses' : 'use'} HDR or automatic colour management. Windows then ignores brightness, contrast, gamma and the other tone settings. Turn it off in Windows display settings to use them.
        </div>
      )}

      <div className="grid items-start gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(320px,400px)]">
        <div className="flex min-w-0 flex-col gap-4 lg:[@media(min-height:860px)]:sticky lg:top-0">
          <Preview grade={on ? grade : NEUTRAL} was={was} comparing={comparing} canCompare={on} onCompare={(held) => compare(keys, held)} />
          <Presets grade={grade} presets={presets} monitors={monitors} keys={keys} onApply={apply} send={send} />
          <div className="callout text-[12.5px] text-muted">
            The app keeps these colours while it runs, also in the tray, and puts them back after sleep or a game. If it is not running nothing holds them.{' '}
            {startWithWindows
              ? 'It starts with Windows.'
              : <>Turn on “Start with Windows” in <button type="button" className="font-semibold text-accent underline" onClick={() => navigate('settings')}>Settings</button> to have them after a restart.</>}
          </div>
        </div>

        <div className="flex min-w-0 flex-col gap-4">
          {GROUPS.map((group) => (
            <GlassCard
              key={group} title={group === 'Shadows, midtones, highlights' ? 'Tones' : group === 'Light' && language() !== 'en' ? told('Light (tones)') : told(group)}
              subtitle={group === 'Shadows, midtones, highlights' ? told(group) : undefined}
            >
              {group === 'Colour balance' && (
                <SegmentedControl<Channel> size="sm" label="Channel" className="mb-3 self-start" value={channel} onChange={setChannel} options={CHANNELS} />
              )}
              <div className="flex flex-col gap-3">{SLIDERS.filter((spec) => spec.group === group).map(slider)}</div>
            </GlassCard>
          ))}
        </div>
      </div>

      <ConfirmKeep
        seconds={confirm?.seconds ?? null}
        onKeep={() => void send('display_color_keep')}
        onBack={() => void send('display_color_revert')}
        onExpired={load}
      />
    </div>
  );
}
