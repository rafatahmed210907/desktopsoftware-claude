import { ExternalLink, Laptop, Monitor, Search } from 'lucide-react';
import { useState } from 'react';
import type { ReactNode } from 'react';
import { HIGHLIGHTS } from '../../data/highlights';
import { openLink } from '../../lib/links';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions, WidgetStatus } from '../../types/widgets';
import { Button } from '../ui/Button';
import { GlassCard } from '../ui/GlassCard';
import { NewSpot } from '../ui/NewMark';
import { ACTIVITIES, ISLANDS, isShown, partsFor } from './catalog';
import { KEYS, MOUSE, TOOLS } from './features';
import type { Tool } from './features';
import { useRendering } from './rendering';
import { WidgetsFrame } from './WidgetsFrame';
import { WidgetTile } from './WidgetTile';

const SOURCE = 'https://github.com/rafatahmed210907/desktopsoftware-claude/tree/main/vendor/smooth';

/** One thing the widgets can do. */
function Feature({ icon: Icon, name, what, state, fresh }: Pick<Tool, 'icon' | 'name' | 'what'> & { state?: { on: boolean; text: string }; fresh?: string | undefined }) {
  const content = (
    <div className="flex h-full items-start gap-3 rounded-[14px] p-3" style={{ background: 'var(--surface-sunken)' }}>
      <Icon size={17} className="mt-0.5 shrink-0 text-accent" aria-hidden />
      <span className="min-w-0">
        <span className="block text-[13px] font-medium text-text">{name}</span>
        <span className="block text-[11.5px] leading-snug text-muted">{what}</span>
        {state && <span className={state.on ? 'mt-1 block text-[11.5px] font-medium text-accent' : 'mt-1 block text-[11.5px] text-faint'}>{state.text}</span>}
      </span>
    </div>
  );
  return <li><NewSpot id={fresh} className="h-full">{content}</NewSpot></li>;
}

const GRID = 'grid grid-cols-1 gap-2.5 sm:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4';

function Pairs({ pairs }: { pairs: [string, string][] }) {
  return (
    <dl className="flex flex-col">
      {pairs.map(([key, what]) => (
        <div key={key} className="flex items-center gap-3 border-b border-[var(--border)] py-2 last:border-0">
          <dt className="w-40 shrink-0">
            <kbd className="rounded-[6px] border border-[var(--border-strong)] px-1.5 py-0.5 text-[11.5px] text-text" style={{ fontFamily: 'inherit' }}>{key}</kbd>
          </dt>
          <dd className="text-[12.5px] text-muted">{what}</dd>
        </div>
      ))}
    </dl>
  );
}

function About({ status }: { status: WidgetStatus }) {
  const Device = status.hasBattery ? Laptop : Monitor;
  const windows = (status.windowsBuild ?? 0) >= 22000 ? 'Windows 11' : 'Windows 10';
  return (
    <GlassCard>
      <div className="grid grid-cols-1 gap-x-10 gap-y-4 lg:grid-cols-2">
        <div className="flex items-start gap-3">
          <Device size={18} className="mt-0.5 shrink-0 text-muted" aria-hidden />
          <div>
            <p className="text-[13px] font-medium text-text">{status.hasBattery ? `This laptop has ${windows}` : `This desktop PC has ${windows}`}{status.windowsBuild ? ` (${status.windowsBuild})` : ''}</p>
            <p className="text-[11.5px] text-muted">{status.hasBattery ? 'The widgets show its battery and power saving.' : 'It has no battery, so the widgets leave battery and power saving out.'}</p>
          </div>
        </div>
        <div>
          <p className="text-[13px] font-medium text-text">{`Made with Smooth ${status.smoothVersion} by fursonek`}</p>
          <p className="text-[11.5px] leading-snug text-muted">Thank you, fursonek, for making it open source (GPL-3.0). The source used here comes with this app’s.</p>
          <div className="mt-2 flex flex-wrap gap-2">
            <Button size="sm" icon={ExternalLink} onClick={() => openLink('https://github.com/fursonek/smooth')}>Smooth on GitHub</Button>
            <Button size="sm" icon={ExternalLink} onClick={() => openLink(SOURCE)}>Source used here</Button>
          </div>
        </div>
      </div>
    </GlassCard>
  );
}

function Inside({ status, options }: { status: WidgetStatus; options: WidgetOptions }) {
  const { rendering } = useRendering(options);
  const [query, setQuery] = useState('');
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const fits = (...texts: string[]) => words.every((word) => texts.join(' ').toLowerCase().includes(word));
  const tools = TOOLS.filter(({ name, what, battery }) => (status.hasBattery || !battery) && fits(name, what));
  const activities = ACTIVITIES.filter(({ label, hint }) => fits('motion island', label, hint));
  const islands = ISLANDS.filter(({ label, hint }) => fits(label, hint));
  const panels = partsFor(status.hasBattery).filter(({ name, what }) => fits(name, what));
  const [keys, mouse] = [KEYS.filter((pair) => fits(...pair)), MOUSE.filter((pair) => fits(...pair))];
  const card = (count: number, title: string, subtitle: string, children: ReactNode, className?: string) =>
    count > 0 && <GlassCard title={title} subtitle={subtitle} {...(className ? { className } : {})}>{children}</GlassCard>;
  return (
    <>
      <div className="relative">
        <Search size={15} className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-muted" aria-hidden />
        <input
          className="field w-full pl-10 text-[13.5px]" style={{ height: 40 }} value={query} placeholder="What are you looking for? Try “colour picker”" aria-label="Search the widgets, tools and keys"
          onChange={(event) => setQuery(event.target.value)} onKeyDown={(event) => event.key === 'Escape' && setQuery('')}
        />
      </div>
      {tools.length + islands.length + activities.length + panels.length + keys.length + mouse.length === 0 && (
        <GlassCard><p className="py-6 text-center text-[13px] text-muted">Nothing matches “{query.trim()}”.</p></GlassCard>
      )}
      {card(tools.length, 'Tools in quick settings', 'Click the network or sound symbols on the bar, or press Win + A.', <ul className={GRID}>{tools.map(({ name, what, icon }) => <Feature key={name} name={name} what={what} icon={icon} fresh={HIGHLIGHTS.find((item) => item.view === 'widgetInside' && item.title === name)?.id} />)}</ul>)}
      {card(islands.length, 'Widgets for the bar', 'A click on one shows more.', (
        <ul className={GRID}>
          {islands.map(({ id, label, hint, icon, fixed }) => {
            const on = isShown(id, options);
            return <Feature key={id} icon={icon} name={label} what={hint} state={{ on, text: fixed && on ? 'Always on the bar' : on ? 'On the bar' : 'Not on the bar' }} />;
          })}
        </ul>
      ))}
      {card(activities.length, 'In the motion island', 'At the top of the screen, only while it goes on.', (
        <ul className={GRID}>
          {activities.map(({ id, label, hint, icon }) => {
            const on = options.notchOn && options.notchShow.includes(id);
            return <Feature key={id} icon={icon} name={label} what={hint} state={{ on, text: on ? 'Shown there' : 'Off' }} />;
          })}
        </ul>
      ))}
      <div className="grid grid-cols-1 items-start gap-4 lg:grid-cols-2">
        {card(keys.length, 'Keys', 'While a program that runs as administrator is in front, this app included, Windows keeps them to itself.', <Pairs pairs={keys} />, mouse.length === 0 ? 'lg:col-span-2' : undefined)}
        {card(mouse.length, 'With the mouse', 'On the bar and its panels.', <Pairs pairs={mouse} />, keys.length === 0 ? 'lg:col-span-2' : undefined)}
      </div>
      {rendering && card(panels.length, 'Panels', 'In your colours and on your wallpaper, with sample data.', (
        <div className="columns-1 gap-4 md:columns-2 2xl:columns-3">
          {panels.filter(({ view }) => rendering.layers[view]).map(({ view, name, what }) => (
            <figure key={view} className="mb-5 break-inside-avoid">
              <WidgetTile view={view} rendering={rendering} options={options} />
              <figcaption className="mt-2 px-1">
                <p className="text-[13px] font-medium text-text">{name}</p>
                <p className="text-[12px] leading-snug text-muted">{what}</p>
              </figcaption>
            </figure>
          ))}
        </div>
      ))}
      {words.length === 0 && <About status={status} />}
    </>
  );
}

export function WidgetInsidePage() {
  const status = useWidgetsStore((s) => s.status);
  return <WidgetsFrame>{(options) => status && <Inside status={status} options={options} />}</WidgetsFrame>;
}
