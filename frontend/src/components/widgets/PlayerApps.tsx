import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { Switch } from '../ui/Switch';
import { cleanSite } from './catalog';
import { ListControl } from './controls';

/** `id|name`, as the widgets write it. */
const parts = (player: string): { id: string; name: string } => {
  const at = player.indexOf('|');
  return at < 0 ? { id: player, name: player } : { id: player.slice(0, at), name: player.slice(at + 1) };
};

/** What cannot be read as an address stays as it was typed, and is refused. */
const site = (text: string) => cleanSite(text) || text.trim();

/** A switch for each program that has played something so far, and the websites that are left out. */
export function PlayerApps({ options }: { options: WidgetOptions }) {
  const apply = useWidgetsStore((s) => s.apply);
  const off = options.playersOff;
  const all = options.players.map(parts);
  const toggle = (id: string) => apply({ playersOff: off.includes(id) ? off.filter((other) => other !== id) : [...off, id] });
  return (
    <div className="flex flex-col gap-2">
      {all.length === 0 && <p className="text-[12px] text-muted">None yet. Play something, and the app that plays it appears here.</p>}
      <ul className="grid gap-x-8 sm:grid-cols-2" aria-label="Apps that have played something">
        {all.map(({ id, name }) => (
          <li key={id} className="flex items-center gap-3 border-t border-border py-2">
            <div className="min-w-0 flex-1" translate="no">
              <p className="truncate text-[13px] font-medium text-text">{name}</p>
              {name !== id && <p className="truncate text-[11.5px] text-muted" title={id}>{id}</p>}
            </div>
            <Switch label={`Music from ${name}`} checked={!off.includes(id)} onChange={() => toggle(id)} />
          </li>
        ))}
      </ul>
      <p className="mt-2 text-[13px] font-medium text-text">Websites that are left out</p>
      <ListControl
        options={options} name="sitesOff" label="Websites that are left out"
        add={{ placeholder: 'https://…', valid: (text) => cleanSite(text) === text, wrong: 'That is not the address of a website.', clean: site }}
      />
      <p className="text-[11.5px] leading-snug text-muted">Paste a link, and the music and lyrics from that website are not shown. Other websites in the same browser still are. Windows names only the browser, so the website is recognised by the title of its tab: the tab has to be in front for a moment while it plays.</p>
    </div>
  );
}
