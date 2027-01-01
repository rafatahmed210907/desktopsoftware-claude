// Mirrors core_widgets in Rust (options.rs FIELDS and desktop.rs Status).

export type WidgetSupport = 'full' | 'windows10' | 'arm' | 'none';

/** How a widget of the bar differs from the others. */
export interface WidgetForm {
  /** 0.75 to 1.3; the greeting up to 1.15. */
  scale: number;
  /** More room at both ends, -4 to 24. */
  padding: number;
  /** More room between the things in it, -4 to 16. */
  spacing: number;
  /** How round it is, 0 to 1. */
  corners: number;
}

/** Where a widget stands while the bar is spread out. */
export type BarSide = 'left' | 'middle' | 'right';

export interface WidgetOptions {
  theme: 'auto' | 'dark' | 'light';
  glass: 'live' | 'wallpaper' | 'solid';
  /** `#rrggbb`, `windows`, or empty for the colours of the wallpaper. */
  accent: string;
  /** Programs whose windows have glass behind them (GLASS_APPS). Windows 11 only. */
  glassApps: string[];
  /** File names of apps that stay as they are, of `others` in glassApps. */
  glassExcept: string[];
  /** File names of apps that have glass even without `others`, such as Paint. */
  glassAlso: string[];
  /** New windows with glass come up with a spring. */
  glassMotion: boolean;
  /** The shadow of the bar and the panels, and how dark it is: 0 to 1.5. */
  shadow: boolean;
  shadowStrength: number;
  /** Notifications come down from the top of the screen instead of into the pill. */
  noteIsland: boolean;
  noteIslandSize: 'auto' | 'small' | 'normal' | 'large';
  noteIslandOn: 'active' | 'main' | 'every';
  noteIslandSpeed: 'smooth' | 'fast' | 'slow';
  /** The motion island at an edge of the screen, and what is shown in it. */
  notchOn: boolean;
  /** The words of the song there, on top of `lyrics`. */
  notchLyrics: boolean;
  notchShow: string[];
  notchScreens: 'main' | 'active' | 'every';
  /** `running`: while something goes on. `always`: also without anything, with the time. `news`: for a while after something has begun or changed. */
  notchWhen: 'running' | 'always' | 'news';
  /** How long it stays for news, and how long it says something: 3 to 60. */
  notchSeconds: number;
  /** It comes when the pointer rests at the middle of the upper edge. */
  notchHover: boolean;
  /** The small pill goes while the pointer is on it. */
  notchAvoid: boolean;
  /** Parts of it that are left out. */
  notchWithout: string[];
  /** What it shows stays on the bar and in the pill as well. */
  notchBarToo: boolean;
  /** Calls also show over a game or video in full screen. */
  notchGames: boolean;
  /** The pill has only pictures and signs, and names for a moment when something is new; or names all the time. */
  notchSmall: 'icons' | 'text';
  notchLook: 'black' | 'glass';
  /** 0.8 to 1.4. */
  notchSize: number;
  /** Of the small pill, before anything opens. */
  notchSmallSize: number;
  /** The bars of the music: by what is heard, or by themselves. */
  musicBars: 'sound' | 'animated';
  /** The edge of the screen it is at, and where along that: 0 to 1, from the left or from above. */
  notchSide: 'top' | 'bottom' | 'left' | 'right';
  /** Tall stands upright, with everything one below the other; auto does so at the left and the right. */
  notchForm: 'auto' | 'wide' | 'tall';
  notchAlong: number;
  /** What windows with glass let through: the blurred wallpaper, or what is behind them. */
  glassBehind: 'wallpaper' | 'live';
  /** What matters more where a window has glass behind it. */
  glassText: 'balanced' | 'clear' | 'glass';
  motion: 'springy' | 'calm';
  size: 'small' | 'normal' | 'large' | 'larger';
  edge: 'bottom' | 'top';
  /** Where Start opens: above the apps, out of the clock pill, or at a place on the screen. */
  startAt: 'apps' | 'pill' | 'left' | 'middle' | 'right';
  hide: 'never' | 'covered' | 'always';
  iconSize: number;
  /** When glass lies behind the whole bar, from one side of the screen to the other. */
  barGlass: 'maximised' | 'open' | 'always' | 'never';
  /** How much of it can be seen, 0.15 to 1. */
  barGlassStrength: number;
  /** Its colour: `#rrggbb`, `app` for that of the window beside the bar, or empty for the wallpaper. */
  barColour: string;
  /** On the Start button: empty for the icon of Smooth, `windows`, `dots`, or the path of a picture. */
  startIcon: string;
  /** The Start button and the Windows key open the Start menu of Windows. */
  windowsStart: boolean;
  /** How much of that colour there is, 0 to 1. */
  barColourStrength: number;
  /** The apps stay in the middle of the screen; the rest grows outwards. */
  appsInMiddle: boolean;
  /** What is beside the apps stands at the left and right edge of the screen. */
  atEdges: boolean;
  /** Where a widget stands then, for those that were told. */
  barSides: Record<string, BarSide>;
  /** Everything gets a little smaller when the bar is full, instead of leaving something out. */
  shrink: boolean;
  /** The pill, and the three buttons beside each other: weather, quick settings, and date and time. */
  showPill: boolean;
  onePanel: boolean;
  /** Minutes; 0 is never. */
  greetEvery: number;
  greetFor: number;
  greetHover: boolean;
  greetBack: boolean;
  showWeather: boolean;
  showQuick: boolean;
  showClock: boolean;
  /** The clock on the bar counts the seconds, too. */
  clockSeconds: boolean;
  /** Tray icons come to the bar by themselves. */
  trayAuto: boolean;
  /** Quick settings show only how many programs run in the background. */
  trayFolded: boolean;
  /** On the bar: the pinned icons, those with an arrow for the others, or only the arrow. */
  trayShows: 'pins' | 'arrow' | 'pill';
  /** The bars of the task manager widget, in their order: `cpu`, `memory`, `disk`, `gpu`. */
  gauges: string[];
  /** The tiles of quick settings in their order, the first four of them large, and those that are switched off. */
  quickTiles: string[];
  quickTilesOff: string[];
  /** The mouse wheel changes the volume over the whole bar, by so many percent a notch, and only with Ctrl. */
  wheelVolume: boolean;
  wheelEverywhere: boolean;
  /** A middle click on the volume icon beside the clock mutes. */
  middleMutes: boolean;
  /** A click on the icon opens all of quick settings, not only its page. */
  netOpensAll: boolean;
  soundOpensAll: boolean;
  wheelStep: number;
  wheelCtrl: boolean;
  allScreens: boolean;
  /** Of all screens, those without the bar, by `WidgetScreen.key`. They keep the Windows taskbar. */
  screensOff: string[];
  floatingPanels: boolean;
  /** The window itself, while pointing at its small picture. */
  barPeek: boolean;
  holdEdge: boolean;
  magnify: boolean;
  /** What is on the bar, from left to right. */
  islands: string[];
  /** Several widgets share one pill, as sections of it. */
  combine: boolean;
  /** Which ones, for each such pill. */
  groups: string[][];
  /** The widgets that don't look like the others, by name. */
  forms: Record<string, WidgetForm>;
  music: boolean;
  timer: boolean;
  stash: boolean;
  todo: boolean;
  notifications: boolean;
  calendar: boolean;
  replaceTaskbar: boolean;
  windowsTaskManager: boolean;
  winKey: boolean;
  altTab: boolean;
  /** How Alt+Tab shows the windows: side by side, as a stack in space, or as a row with the others turned aside. */
  switcherStyle: 'grid' | 'flip' | 'cover';
  /** The windows of the row are reflected in the floor. */
  switcherReflections: boolean;
  /** Of the windows in both 3D styles. */
  switcherSize: number;
  clipboardKey: boolean;
  clipboardHistory: boolean;
  /** Leaves out what looks like an access key. */
  skipSecrets: boolean;
  /** `auto`, or the code of a language. */
  language: string;
  /** What the widgets call you; empty for the name of the account. */
  name: string;
  clock: 'auto' | 'h24' | 'h12';
  weekStartsMonday: boolean;
  volumeKeys: boolean;
  stepAside: boolean;
  /** 0.3 (clear) to 0.95 (nearly solid). */
  tint: number;
  font: string;
  speed: 'relaxed' | 'normal' | 'snappy';
  scrollTitles: boolean;
  albumColour: boolean;
  appsOn: 'everywhere' | 'main-and-own' | 'own';
  reserveSpace: boolean;
  middleClickCloses: boolean;
  labels: boolean;
  /** Unread messages and progress on the icons. */
  badges: boolean;
  diskShows: 'free' | 'activity';
  hiddenApps: string[];
  focusMinutes: number;
  searchEngine: 'google' | 'duck-duck-go' | 'bing' | 'brave';
  /** The browser of the search button; empty asks. */
  searchBrowser: string;
  searchWindow: 'small' | 'medium' | 'large' | 'full';
  findFiles: boolean;
  recentFiles: boolean;
  /** The apps used last, before everything else in Start and in the search. */
  recentApps: boolean;
  /** The words of the song, from lrclib.net. */
  lyrics: boolean;
  allApps: boolean;
  doNotDisturb: boolean;
  alertsInPill: boolean;
  /** Long notifications open, so that all of the text can be read. */
  alertsFull: boolean;
  /** Windows shows no banners of its own meanwhile. Not in the edition of the Store. */
  hideBanners: boolean;
  alertSeconds: number;
  /** Notifications wait quietly every day between quietFrom and quietTo. */
  quietHours: boolean;
  /** Minutes after midnight. An end before the beginning means the hours go over midnight. */
  quietFrom: number;
  quietTo: number;
  loginCodes: boolean;
  screenshots: boolean;
  agents: 'off' | 'needed' | 'all';
  muted: string[];
  aiClaude: boolean;
  aiCodex: boolean;
  aiT3: boolean;
  aiSources: string[];
  aiDetail: 'rings' | 'numbers' | 'names';
  aiCount: 'left' | 'used';
  aiLimit: 'fullest' | 'session' | 'week';
  aiWarn: boolean;
  town: WidgetTown | null;
  units: 'celsius' | 'fahrenheit';
  calendars: string[];
  github: string;
  /** Who the downloads widget watches: `steam`, `epic`, ... */
  downloadSources: string[];
  downloadsTell: boolean;
  /** A ring around the browser on the bar while it downloads. */
  downloadsRing: boolean;
  /** More browsers with such a ring, by their whole path. */
  downloadsOwn: string[];
  /** Cards on the wallpaper, and on the picture of the lock screen. */
  desktopOn: boolean;
  lockOn: boolean;
  /** The shortcuts of Windows on the desktop: always there, gone while nobody uses the PC, or gone. */
  desktopIcons: 'show' | 'idle' | 'hide';
  /** The cards: always there, or only while nobody uses the PC. */
  desktopShown: 'always' | 'idle';
  /** All but the cards and the bar is blurred while nobody uses the PC. */
  desktopBlur: boolean;
  /** Seconds without a key or the mouse: for all that waits for that, the overlays too. */
  desktopIconsAfter: number;
  /** What else rests meanwhile, and whether only a key or a click ends it. */
  idleHideWindows: boolean;
  idleHideBar: boolean;
  idleHidePointer: boolean;
  idleWakeClick: boolean;
  /** Keys of the screens that stay as they are meanwhile. All others go idle. */
  idleScreensOff: string[];
  desktopItems: DeskItem[];
}

export type DeskKind = 'title' | 'clock' | 'calendar' | 'todo' | 'note' | 'weather' | 'music' | 'system' | 'batteries' | 'power' | 'picture' | 'folder' | 'lyrics';
export type DeskAnchor = 'top-left' | 'top' | 'top-right' | 'left' | 'middle' | 'right' | 'bottom-left' | 'bottom' | 'bottom-right';
export type DeskSize = 'small' | 'medium' | 'large';
/** What is behind a card: `glass` follows the theme, `plain` has nothing. */
export type DeskStyle = 'glass' | 'dark' | 'light' | 'plain';

/** A card on the desktop or the lock screen. */
export interface DeskItem {
  kind: DeskKind;
  /** On the lock screen, not on the desktop. */
  lock: boolean;
  /** `WidgetScreen.key`; empty for the main one. */
  screen: string;
  anchor: DeskAnchor;
  /** To the right and down from the anchor, in ten-thousandths of the screen. */
  x: number;
  y: number;
  size: DeskSize;
  style: DeskStyle;
  /** Of a title or a note. */
  text: string;
  /** Of a picture. */
  file: string;
  /** On a clock. */
  seconds: boolean;
  /** When a note was written, in seconds on the user's clock; 0 if nobody knows. */
  edited: number;
  /** In a folder: apps by their ids, programs and shortcuts by their paths. Its name is `text`. */
  apps: string[];
}

/** One of them, painted by the widgets program. */
export interface DeskPicture {
  image: string;
  size: [number, number];
  radius: number;
  /** Colours of its glass; null for a card without a background. */
  ground: Record<'top' | 'bottom' | 'rim', [number, number, number, number]> | null;
}

export interface WidgetTown {
  name: string;
  region: string;
  lat: number;
  lon: number;
}

/** A program that has a window open, or had one while the app ran. */
export interface WidgetProgram {
  /** File name in small letters. */
  file: string;
  name: string;
  running: boolean;
}

/** A connected screen. */
export interface WidgetScreen {
  /** Its model and where it is plugged in; stays the same. */
  key: string;
  /** The number Windows gives it. */
  number: number;
  /** Empty for the screen of a laptop. */
  name: string;
  primary: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  /** What bars leave free: left, top, width, height. */
  work?: [number, number, number, number];
  /** Its scale in Windows: 96 is 100 %. */
  dpi?: number;
  /** Windows has a taskbar for it. */
  taskbar: boolean;
}

export interface WidgetStatus {
  support: WidgetSupport;
  windowsBuild: number | null;
  /** A laptop or tablet. */
  hasBattery: boolean;
  /** False only when the app's folder is incomplete. */
  available: boolean;
  smoothVersion: string;
  running: boolean;
  /** Running beside the Windows taskbar. */
  trial: boolean;
  /** The transparency effects of Windows; without them nothing has glass. */
  transparency: boolean;
  taskbarHidden: boolean;
  startWithWindows: boolean;
  /** Who chooses the picture of the lock screen. */
  lockScreen?: 'picture' | 'spotlight' | 'slideshow' | 'managed';
  /** Tray icons pinned to the bar. */
  trayIcons: number;
  /** The main one first. */
  screens: WidgetScreen[];
  options: WidgetOptions | null;
  optionsError: string | null;
}

/** The Apple Account whose calendar, reminders and notes the widgets show. */
export interface IcloudAccount {
  /** The helper for it comes with this copy of the app. */
  available: boolean;
  /** The email address, once signed in. */
  account: string | null;
  /** The widgets show what is in iCloud. */
  on: boolean;
  /** Apple wants the user to sign in again. */
  ended: boolean;
}
