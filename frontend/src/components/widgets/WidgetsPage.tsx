import {
  AppWindow, BellRing, ChevronRight, CloudSun, Keyboard, LayoutDashboard, LayoutPanelLeft, Palette, PanelBottom, Pill, Play, Power, Sparkles, Undo2,
} from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import { useState } from 'react';
import type { ReactNode } from 'react';
import { useControlLevel } from '../../stores/controlLevel';
import { useUiStore } from '../../stores/uiStore';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { ViewId } from '../../types/models';
import type { WidgetOptions, WidgetStatus } from '../../types/widgets';
import { Button } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { StatusDot } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { AGREED } from './agreed';
import { supportWarning } from './catalog';
import { DesktopPreview } from './DesktopPreview';
import { MinimalControls, StylePicker } from './Minimal';
import { summaryOf } from './summary';
import { WidgetsLogo } from './WidgetsLogo';
import { Note, WidgetsFrame } from './WidgetsFrame';

function stateOf(status: WidgetStatus): { title: string; text: string } {
  if (status.trial) return { title: 'You’re trying the widgets', text: 'They run beside your taskbar and take no keys.' };
  if (status.running) return { title: 'Widgets are on', text: 'Click the pill or the clock on the bar, or press the Windows key for Start.' };
  return { title: 'Widgets are off', text: 'Swap the taskbar and Start for a floating glass bar in the colours of your wallpaper.' };
}

/** The desktop as it looks, and the big switch. `children` stand below it. */
function Hero({ status, options, children }: { status: WidgetStatus; options: WidgetOptions; children?: ReactNode }) {
  const { busy, start, stop } = useWidgetsStore();
  const [asking, setAsking] = useState(false);
  const { title, text } = stateOf(status);
  const warning = supportWarning(status);
  const blocked = status.support === 'none' || !status.available;
  const turnOn = () => (localStorage.getItem(AGREED) ? void start(false) : setAsking(true));
  const idle = (task: typeof busy) => busy !== null && busy !== task;
  return (
    <GlassCard>
      <div className="grid grid-cols-1 items-start gap-x-6 gap-y-4 lg:grid-cols-[minmax(0,1.25fr)_minmax(0,1fr)]">
        <DesktopPreview options={options} />
        <div className="flex min-w-0 flex-col gap-4">
          <div className="flex items-center gap-3.5">
            <WidgetsLogo size={48} />
            <div className="min-w-0 flex-1">
              <h2 className="flex items-center gap-2.5 font-display text-[20px] font-semibold tracking-tight text-text">
                {status.running && <StatusDot tone={status.trial ? 'accent' : 'good'} />}
                {title}
              </h2>
              <p className="mt-0.5 text-[12.5px] leading-snug text-muted">{text}</p>
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {(!status.running || status.trial) && (
              <Button size="lg" variant="primary" icon={Power} onClick={turnOn} loading={busy === 'start'} disabled={blocked || idle('start')}>
                Turn on
              </Button>
            )}
            {status.running ? (
              <Button size="lg" variant="secondary" icon={Power} onClick={() => void stop()} loading={busy === 'stop'} disabled={idle('stop')}>
                {status.trial ? 'Stop trying' : 'Turn off'}
              </Button>
            ) : (
              <Button size="lg" variant="secondary" icon={Play} onClick={() => void start(true)} loading={busy === 'try'} disabled={blocked || idle('try')}>
                Try beside the taskbar
              </Button>
            )}
          </div>
          {!status.available && <Note tone="bad">The widgets program is missing from the app’s folder. Install the app again to get it back.</Note>}
          {warning && <Note tone={status.support === 'none' ? 'bad' : 'warn'}>{warning}</Note>}
          {status.taskbarHidden && !status.running && (
            <Note tone="warn">
              <span className="flex flex-wrap items-center gap-3">
                The Windows taskbar is still hidden.
                <Button size="sm" variant="secondary" icon={Undo2} onClick={() => void stop()} disabled={busy !== null}>Bring it back now</Button>
              </span>
            </Note>
          )}
          {children}
        </div>
      </div>
      <ConfirmDialog
        open={asking}
        title="Turn on the widgets?"
        confirmLabel="Turn on"
        onCancel={() => setAsking(false)}
        onConfirm={() => {
          localStorage.setItem(AGREED, '1');
          setAsking(false);
          void start(false);
        }}
        body={
          <span className="flex flex-col gap-2">
            <span>They take the place of the Windows taskbar, Start, Alt + Tab, Win + V and quick settings until you turn them off.</span>
            <span>No system file is changed, and the taskbar comes back when you turn them off.</span>
            {warning && <span className="font-medium text-warn">{warning}</span>}
          </span>
        }
      />
    </GlassCard>
  );
}

/** Pages of Advanced control, as cards that say how things are now. */
const CARDS: { view: ViewId; title: string; what: string; icon: LucideIcon }[] = [
  { view: 'widgetBar', title: 'Bar', what: 'What is on it, and where it sits', icon: PanelBottom },
  { view: 'widgetLook', title: 'Look', what: 'Colour, glass, size and movement', icon: Palette },
  { view: 'widgetWindows', title: 'Window glass', what: 'Glass behind your other apps', icon: AppWindow },
  { view: 'widgetDesktop', title: 'Desktop & lock screen', what: 'Cards on your wallpaper', icon: LayoutDashboard },
  { view: 'widgetNotch', title: 'Motion island', what: 'What goes on, at the edge of the screen', icon: Pill },
  { view: 'widgetPanels', title: 'Panels and search', what: 'The home panel and Start', icon: LayoutPanelLeft },
  { view: 'widgetAlerts', title: 'Notifications', what: 'Where they appear, and when not', icon: BellRing },
  { view: 'widgetKeys', title: 'Keys and privacy', what: 'What the widgets take over and keep', icon: Keyboard },
  { view: 'widgetAccounts', title: 'Weather and accounts', what: 'Town, calendars, language, AI limits', icon: CloudSun },
  { view: 'widgetInside', title: 'What’s inside', what: 'Every widget, tool and shortcut', icon: Sparkles },
];

function PageCard({ card, options }: { card: (typeof CARDS)[number]; options: WidgetOptions }) {
  const navigate = useUiStore((s) => s.navigate);
  const { view, title, what, icon: Icon } = card;
  const now = summaryOf(view, options);
  return (
    <button
      type="button" onClick={() => navigate(view)}
      className="panel glass group flex min-h-[118px] flex-col gap-2 p-4 text-left transition-transform active:scale-[0.98]"
    >
      <span className="flex items-center gap-2.5">
        <Icon size={18} className="shrink-0 text-accent" aria-hidden />
        <span className="flex-1 font-display text-[15px] font-semibold tracking-tight text-text">{title}</span>
        <ChevronRight size={15} className="shrink-0 text-faint transition-transform group-hover:translate-x-0.5" aria-hidden />
      </span>
      <span className="text-[12px] leading-snug text-muted">{what}</span>
      <span className="mt-auto line-clamp-2 text-[12.5px] font-medium leading-snug text-text">{now}</span>
    </button>
  );
}

/** What helps when something is wrong, in both levels. */
function Help({ status }: { status: WidgetStatus }) {
  const { busy, stop, openSettings } = useWidgetsStore();
  const item = (title: string, hint: string, control: ReactNode) => (
    <div className="flex min-w-[260px] flex-1 flex-col items-start gap-2">
      <div className="flex-1">
        <p className="text-[13px] font-medium text-text">{title}</p>
        <p className="mt-0.5 text-[11.5px] leading-snug text-muted">{hint}</p>
      </div>
      {control}
    </div>
  );
  return (
    <GlassCard title="If something is not right">
      <div className="flex flex-wrap gap-x-10 gap-y-5">
        {item('Taskbar missing?', 'Ends the widgets and brings the Windows taskbar back. It normally returns by itself.', (
          <Button size="sm" icon={Undo2} onClick={() => void stop()} disabled={busy !== null || !(status.running || status.taskbarHidden)}>Bring it back</Button>
        ))}
        {item('Tray icons and Claude Code', 'Choosing single tray icons, names for your devices and connecting Claude Code are in the widgets’ own window.', (
          <Button size="sm" icon={AppWindow} onClick={() => void openSettings()} disabled={!status.running}>{status.running ? 'Open that window' : 'Turn the widgets on first'}</Button>
        ))}
      </div>
    </GlassCard>
  );
}

function Home({ status, options }: { status: WidgetStatus; options: WidgetOptions }) {
  const advanced = useControlLevel((s) => s.level === 'advanced');
  if (!advanced) {
    return (
      <>
        <Hero status={status} options={options}><StylePicker options={options} /></Hero>
        <MinimalControls options={options} />
        <Help status={status} />
      </>
    );
  }
  return (
    <>
      <Hero status={status} options={options} />
      <nav aria-label="Pages of the widgets" className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4">
        {CARDS.map((card) => <PageCard key={card.view} card={card} options={options} />)}
      </nav>
      <Help status={status} />
    </>
  );
}

export function WidgetsPage() {
  const status = useWidgetsStore((s) => s.status);
  return <WidgetsFrame>{(options) => status && <Home status={status} options={options} />}</WidgetsFrame>;
}
