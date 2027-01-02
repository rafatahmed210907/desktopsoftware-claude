import {
  AppWindow,
  BatteryCharging,
  BatteryMedium,
  Bell,
  Bot,
  Calculator,
  CalendarClock,
  CalendarDays,
  Camera,
  Clock,
  CircuitBoard, CloudSun,
  Cpu,
  Download,
  FolderOpen,
  GitBranch,
  HardDrive,
  Image,
  Inbox,
  LayoutGrid,
  ListTodo,
  MemoryStick,
  MessageSquare,
  Mic,
  Monitor,
  Music,
  Network,
  NotebookPen,
  PhoneIncoming,
  Pin,
  RectangleEllipsis,
  Settings,
  Smartphone,
  SquareActivity,
  SquareMenu,
  SquareTerminal,
  Sun,
  Thermometer,
  Timer,
  Volume2,
  Headphones,
  Search,
  Gamepad2,
  Wifi,
} from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import type { WidgetOptions, WidgetProgram, WidgetStatus } from '../../types/widgets';

export interface IslandInfo {
  id: string;
  label: string;
  hint: string;
  icon: LucideIcon;
  /** Its place in the row is always kept. */
  fixed?: boolean;
}

/** What can be taken off the bar although its place is kept: with an option of its own, and not by leaving the row. */
export const BAR_PARTS = [
  { option: 'showPill', island: 'pill', label: 'Pill', hint: 'The greeting, your music and the next appointment. Without it, it still comes for a moment with a notification, a screenshot or the volume, and with a timer', icon: RectangleEllipsis },
  { option: 'showWeather', island: 'status', label: 'Weather', hint: 'Once you have set your town', icon: CloudSun },
  { option: 'showQuick', island: 'status', label: 'Network, sound and battery', hint: 'Opens quick settings, as Win + A does', icon: Wifi },
  { option: 'showClock', island: 'status', label: 'Date and time', hint: 'Opens the calendar and your notifications, as Win + N does', icon: Clock },
] as const;

/** Is this one seen on the bar? */
export function isShown(id: string, options: WidgetOptions): boolean {
  const parts = BAR_PARTS.filter(({ island }) => island === id);
  return options.islands.includes(id) && (parts.length === 0 || parts.some(({ option }) => options[option]));
}

/** Everything that can be on the bar. */
export const ISLANDS: IslandInfo[] = [
  { id: 'status', label: 'Weather, sound and time', hint: 'Each of its buttons has a switch below', icon: CloudSun, fixed: true },
  { id: 'pill', label: 'Pill', hint: 'Greeting, music, timer, notifications; opens the home panel', icon: RectangleEllipsis, fixed: true },
  { id: 'apps', label: 'Apps', hint: 'Start, pinned and open apps', icon: AppWindow, fixed: true },
  { id: 'memory', label: 'Memory', hint: 'How much RAM is in use', icon: MemoryStick },
  { id: 'cpu', label: 'Processor', hint: 'Load, with a small graph', icon: Cpu },
  { id: 'heat', label: 'Temperature', hint: 'Graphics card, and the processor while MSI Afterburner, Core Temp or HWiNFO runs. Opens the drives, too', icon: Thermometer },
  { id: 'gpu', label: 'Graphics card', hint: 'Load, with a small graph. Opens its memory, temperature and the programs that use it', icon: CircuitBoard },
  { id: 'disk', label: 'Disks', hint: 'Free space', icon: HardDrive },
  { id: 'network', label: 'Network', hint: 'Download and upload speed', icon: Network },
  { id: 'ai', label: 'AI limits', hint: 'What is left of your Claude or Codex plan', icon: Bot },
  { id: 'github', label: 'GitHub activity', hint: 'Needs your user name, under Weather & accounts', icon: GitBranch },
  { id: 'screen-time', label: 'Screen time', hint: 'Time spent in apps today', icon: Smartphone },
  { id: 'wallpaper', label: 'Wallpaper', hint: 'Change it from the bar', icon: Image },
  { id: 'tray', label: 'Tray icons', hint: 'Apps in the background. Switch single ones off in quick settings', icon: Pin },
  { id: 'task-manager', label: 'Task Manager', hint: 'Processes, hardware, startup apps and services', icon: SquareActivity },
  { id: 'batteries', label: 'Device batteries', hint: 'Wireless mice, headsets, keyboards and controllers', icon: BatteryMedium },
  { id: 'voice', label: 'Voice chat', hint: 'Only there while you are in a call, such as on Discord', icon: Headphones },
  { id: 'music', label: 'Music', hint: 'The cover as a round button that opens the player. Only there while something plays', icon: Music },
  { id: 'search', label: 'Search button', hint: 'Finds apps, settings and files, and opens a small browser window', icon: Search },
  { id: 'downloads', label: 'Downloads', hint: 'Games and files on their way. Only there while something downloads', icon: Download },
  { id: 'steam', label: 'Steam', hint: 'Your games with their covers, downloads and Big Picture. Only there where Steam is', icon: Gamepad2 },
  { id: 'show-desktop', label: 'Show desktop', hint: 'Hides all windows and brings them back', icon: Monitor },
];

/** Who the downloads widget can watch. */
export const DOWNLOAD_SOURCES: { id: string; label: string; hint: string }[] = [
  { id: 'steam', label: 'Steam', hint: 'Percent, speed, time left and the cover' },
  { id: 'epic', label: 'Epic Games', hint: 'Installs, with a rough percent' },
  { id: 'ea', label: 'EA app', hint: 'Only that it is busy, and how fast it writes' },
  { id: 'ubisoft', label: 'Ubisoft Connect', hint: 'Only that it is busy, and how fast it writes' },
  { id: 'battle-net', label: 'Battle.net', hint: 'Only that it is busy, and how fast it writes' },
  { id: 'gog', label: 'GOG Galaxy', hint: 'Only that it is busy, and how fast it writes' },
  { id: 'store', label: 'Microsoft Store and Xbox', hint: 'Percent and speed, with pause and resume' },
  { id: 'browsers', label: 'Web browsers', hint: 'Files arriving in your Downloads folder: percent, speed and time left' },
];

/** Parts of the motion island that can be left out, whatever it shows. */
export const NOTCH_PIECES: { id: string; label: string; hint: string }[] = [
  { id: 'bars', label: 'Moving bars beside the song', hint: 'In the pill, while music plays' },
  { id: 'artist', label: 'Artist below the title', hint: 'Lyrics have a switch of their own' },
  { id: 'players', label: 'Button for the next player', hint: 'Only there while two or more of them have music' },
  { id: 'loud', label: 'Volume in the card of the song', hint: 'The slider below the buttons' },
  { id: 'beside', label: 'Small pills beside it', hint: 'For the third and fourth thing that go on. Without them, a small arrow leads there' },
  { id: 'earlier', label: 'Tab with earlier notifications', hint: 'In the open card' },
  { id: 'today', label: 'Tab for today', hint: 'The week and your appointments, in the open card' },
  { id: 'settings', label: 'Button for the settings', hint: 'In the corner of the open card' },
];

/** What the motion island can show, the most important first. */
export const ACTIVITIES: { id: string; label: string; hint: string; icon: LucideIcon }[] = [
  { id: 'calls', label: 'Incoming calls', hint: 'Who calls, with Answer and Decline where the program allows it', icon: PhoneIncoming },
  { id: 'voice', label: 'Voice chat', hint: 'Discord, Teams, Zoom and others: how long, mute, and whether you are heard', icon: Mic },
  { id: 'timer', label: 'Timer and focus', hint: 'The time left, pause and end', icon: Timer },
  { id: 'agents', label: 'AI agents', hint: 'Those in T3 Code that wait for your answer', icon: Bot },
  { id: 'camera', label: 'Camera in use', hint: 'Which program uses it', icon: Camera },
  { id: 'downloads', label: 'Downloads', hint: 'Games and files: percent and time left, and when one is ready', icon: Download },
  { id: 'music', label: 'Music', hint: 'Cover, title, position and the buttons of the player', icon: Music },
  { id: 'events', label: 'Next appointment', hint: 'Within the hour, with Join for a meeting on the internet', icon: CalendarClock },
  { id: 'messages', label: 'Notifications', hint: 'Who wrote and what, and login codes to copy', icon: MessageSquare },
  { id: 'devices', label: 'Device batteries', hint: 'When headphones, a mouse or a controller connects, or runs low', icon: Headphones },
  { id: 'charging', label: 'Battery of this PC', hint: 'When you plug it in, or it runs low', icon: BatteryCharging },
  { id: 'volume', label: 'Volume', hint: 'While you change it', icon: Volume2 },
  { id: 'brightness', label: 'Screen brightness', hint: 'On a laptop, when you change it with its keys', icon: Sun },
];

/** Programs whose windows can have the glass of the widgets behind them. */
export const GLASS_APPS: { id: string; label: string; hint?: string; icon: LucideIcon }[] = [
  { id: 'explorer', label: 'File Explorer', hint: 'With its dialogs, such as Properties and Run', icon: FolderOpen },
  { id: 'settings', label: 'Windows Settings', icon: Settings },
  { id: 'menus', label: 'Classic right-click menus', hint: 'Such as Show more options, in every program. The new menu of the desktop has glass from Windows', icon: SquareMenu },
  { id: 'notepad', label: 'Notepad', icon: NotebookPen },
  { id: 'calculator', label: 'Calculator', icon: Calculator },
  { id: 'terminal', label: 'Terminal', hint: 'And other console windows', icon: SquareTerminal },
  { id: 'others', label: 'Every other app', hint: 'Such as Discord or your browser. Pictures and videos let the background through as well, unless they are full screen', icon: LayoutGrid },
];

export type PanelKey = 'music' | 'timer' | 'stash' | 'todo' | 'notifications' | 'calendar';

/** Parts of the home panel, which opens from the pill, and of what the clock opens. */
export const PANELS: { key: PanelKey; label: string; hint: string; icon: LucideIcon }[] = [
  { key: 'music', label: 'Music', hint: 'What is playing, with controls', icon: Music },
  { key: 'timer', label: 'Timer and focus', hint: 'Quick timers and focus sessions', icon: Timer },
  { key: 'stash', label: 'Stash', hint: 'Things you copied or dropped on the pill', icon: Inbox },
  { key: 'todo', label: 'To-do', hint: 'A short list of your own', icon: ListTodo },
  { key: 'notifications', label: 'Notifications', hint: 'What your apps told you', icon: Bell },
  { key: 'calendar', label: 'Calendar', hint: 'The week and your events', icon: CalendarDays },
];

/** What decides whether a program without a switch of its own has glass. */
type GlassChoice = Pick<WidgetOptions, 'glassApps' | 'glassExcept' | 'glassAlso'>;

/** Whether an app that comes with Windows has glass: by itself, or as one of all others. */
export function hasGlass({ glassApps, glassExcept, glassAlso }: GlassChoice, file: string): boolean {
  return glassAlso.includes(file) || (glassApps.includes('others') && !glassExcept.includes(file));
}

/** The lists after switching these apps. They keep it whatever happens to the switch for all others. */
export function switchGlass({ glassExcept, glassAlso }: GlassChoice, files: string[], on: boolean): Pick<GlassChoice, 'glassExcept' | 'glassAlso'> {
  const without = (list: string[]) => list.filter((file) => !files.includes(file));
  return on
    ? { glassAlso: [...without(glassAlso), ...files], glassExcept: without(glassExcept) }
    : { glassAlso: without(glassAlso), glassExcept: [...without(glassExcept), ...files] };
}

/** The widgets by the name they are painted under. */
export function partsFor(battery: boolean): { view: string; name: string; what: string }[] {
  return [
    { view: 'home', name: 'Home panel', what: 'Opens from the pill: music, timer, copied things and to-do list.' },
    { view: 'day', name: 'Calendar and notifications', what: 'Opens from the clock: the week or the month, your appointments and what has come in.' },
    { view: 'start', name: 'Start and search', what: 'Apps, files, settings, sums and the web, on the Windows key.' },
    {
      view: 'quick', name: 'Quick settings',
      what: battery ? 'Wi-Fi, Bluetooth, sound, brightness, colour picker, screenshot, battery and power saving.' : 'Network, Bluetooth, sound, colour picker, screenshot and the brightness of your monitor.',
    },
    { view: 'clips', name: 'Clipboard', what: 'Texts, links, colours and pictures you copied, on Win + V.' },
    { view: 'weather', name: 'Weather', what: 'Now, the next hours and the week, once you set your town.' },
    { view: 'sound', name: 'Sound', what: 'Where it plays, and a volume for each app.' },
    { view: 'widget-cpu', name: 'Processor', what: 'Load over time and the apps behind it.' },
    { view: 'widget-memory', name: 'Memory', what: 'What uses your RAM.' },
    { view: 'widget-disk', name: 'Disks', what: 'Free space on every drive.' },
    { view: 'widget-taskmanager', name: 'Task Manager', what: 'Processes, hardware with a graph for each part, app history, startup apps, users, details and services.' },
    { view: 'widget-batteries', name: 'Device batteries', what: 'Your wireless mouse, headset, keyboard and controller, once it is on the bar.' },
    { view: 'widget-voice', name: 'Voice chat', what: 'While you talk on Discord or another program: how long, a level meter, its volume and a button that mutes your microphone.' },
    { view: 'widget-music', name: 'Music', what: 'Opens from the round cover on the bar: the buttons of the player, its volume, and the lyrics if you like.' },
    { view: 'widget-search', name: 'Search button', what: 'Find apps, settings and files as in Start, or open your browser in a small window.' },
    { view: 'widget-downloads', name: 'Downloads', what: 'A game on its way, with its cover, speed and time left.' },
    { view: 'widget-downloads-many', name: 'Several downloads', what: 'All of them added up, each with its own line.' },
    { view: 'widget-steam', name: 'Steam', what: 'Your games with their covers, a click starts one. Downloads, Big Picture and Steam itself at the top.' },
    { view: 'note', name: 'Notification island', what: 'Notifications at the top of the screen, if you like.' },
  ];
}

export function islandInfo(id: string): IslandInfo {
  return ISLANDS.find((island) => island.id === id) ?? { id, label: id, hint: 'Added by a newer version', icon: RectangleEllipsis };
}

/** Puts an island on the bar next to the others, or takes it off. The desktop button has its place in the corner. */
export function toggleIsland(order: string[], id: string): string[] {
  if (order.includes(id)) return order.filter((item) => item !== id);
  if (id === 'show-desktop') return [...order, id];
  // The search button stands left of the pill, where the hand goes for it.
  const pill = order.indexOf('pill');
  return id === 'search' && pill >= 0 ? [...order.slice(0, pill), id, ...order.slice(pill)] : [id, ...order];
}

/** Moves the item at `index` by `step` places, staying inside the list. */
export function moveIsland(order: string[], index: number, step: -1 | 1): string[] {
  const target = index + step;
  if (target < 0 || target >= order.length) return order;
  const next = [...order];
  const [item] = next.splice(index, 1);
  if (item !== undefined) next.splice(target, 0, item);
  // Nothing goes past the button in the corner; only the button itself leaves it.
  return order.at(-1) === 'show-desktop' && index !== order.length - 1 && next.at(-1) !== 'show-desktop' ? order : next;
}

/** What to say about this version of Windows, or null when all is well. */
export function supportWarning(status: Pick<WidgetStatus, 'support'>): string | null {
  switch (status.support) {
    case 'full':
      return null;
    case 'windows10':
      return 'The widgets are made for Windows 11. On Windows 10 they start, but the glass is a still picture of your wallpaper, and their authors don’t support it. Try them first.';
    case 'arm':
      return 'The widgets have never been tested on Windows for ARM. Try them first.';
    case 'none':
      return 'The widgets can’t run on this version of Windows.';
  }
}

/** An address of a calendar as the widgets need it: Apple gives out webcal:// ones. */
export const cleanCalendar = (text: string) => text.trim().replace(/^webcal:\/\//i, 'https://');

/** The website of any link, as the widgets know it: `youtube.com`. Empty if it is no address. */
export function cleanSite(link: string): string {
  const host = link.trim().toLowerCase().replace(/^[a-z]+:\/\//, '').replace(/[/?#].*$/s, '').replace(/:\d*$/, '').replace(/^(www|m)\./, '');
  if (!/^([\p{L}\p{N}-]{1,63}\.)+[\p{L}\p{N}-]{2,63}$/u.test(host) || /\.\d+$/.test(host)) return '';
  return host === 'youtu.be' ? 'youtube.com' : host;
}

/** A path as Explorer copies it, without its quotes. */
export const cleanPath = (text: string) => text.trim().replace(/^"(.*)"$/, '$1');

/** The name of a GitHub user, also from the address of the profile. */
export const cleanGithub = (text: string) => text.trim().replace(/\/+$/, '').split(/[/@]/).at(-1) ?? '';

/** Open programs and those switched off before, by name. */
export function mergePrograms(open: WidgetProgram[], without: string[]): WidgetProgram[] {
  const known = new Set(open.map(({ file }) => file));
  const closed = without.filter((file) => !known.has(file)).map((file) => ({ file, name: file.replace(/\.exe$/, ''), running: false }));
  return [...open, ...closed].sort((a, b) => Number(b.running) - Number(a.running) || a.name.localeCompare(b.name));
}
