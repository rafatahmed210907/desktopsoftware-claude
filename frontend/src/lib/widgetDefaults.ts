import type { DeskAnchor, DeskKind, DeskItem, DeskSize, DeskStyle, WidgetOptions } from '../types/widgets';

const card = (kind: DeskKind, lock: boolean, anchor: DeskAnchor, x: number, y: number, size: DeskSize, style: DeskStyle): DeskItem => ({
  kind, lock, screen: '', anchor, x, y, size, style, text: '', file: '', seconds: kind === 'clock', edited: 0, apps: [],
});

/** What the widgets start with; the same as in core_widgets (options.rs). For the browser preview and tests. */
export const WIDGET_DEFAULTS: WidgetOptions = {
  theme: 'auto', glass: 'live', accent: '', glassApps: ['explorer', 'settings', 'menus', 'notepad', 'calculator', 'terminal'], glassMotion: false, glassBehind: 'wallpaper', shadow: true, shadowStrength: 1, noteIsland: false, noteIslandSize: 'auto', noteIslandOn: 'active', noteIslandSpeed: 'smooth', glassText: 'balanced', motion: 'springy', size: 'normal',
  onePanel: false, greetEvery: 0, greetFor: 6, greetHover: false, greetBack: false,
  showPill: true, showWeather: true, showQuick: true, showClock: true, clockSeconds: false,
  edge: 'bottom', startAt: 'apps', hide: 'never', iconSize: 26, barGlass: 'maximised', barGlassStrength: 1, barColour: 'app', startIcon: '', windowsStart: false, barColourStrength: 1, appsInMiddle: true, atEdges: false, barSides: {}, shrink: false, trayAuto: true, trayFolded: false, trayShows: 'pins', gauges: ['cpu', 'memory', 'disk'],
  quickTiles: ['wifi', 'bluetooth', 'sound', 'power', 'quiet', 'focus', 'theme', 'screenshot', 'picker', 'night-light', 'displays', 'accessibility', 'keyboard'], quickTilesOff: [], wheelVolume: true, middleMutes: true, netOpensAll: false, soundOpensAll: false, wheelEverywhere: true, wheelStep: 2, wheelCtrl: false,
  allScreens: true, screensOff: [], floatingPanels: false, barPeek: true, holdEdge: false, magnify: true,
  islands: ['disk', 'memory', 'search', 'pill', 'apps', 'cpu', 'downloads', 'voice', 'tray', 'status', 'ai', 'steam', 'show-desktop'],
  combine: false, groups: [['disk', 'memory', 'cpu']], forms: {},
  music: true, timer: true, stash: true, todo: true, notifications: true, calendar: true,
  replaceTaskbar: true, winKey: true, altTab: true, windowsTaskManager: false, switcherStyle: 'grid', switcherReflections: true, switcherSize: 1, clipboardKey: true, clipboardHistory: true, skipSecrets: true,
  glassExcept: [], glassAlso: [], language: 'auto', name: '', clock: 'auto', weekStartsMonday: true, volumeKeys: true, stepAside: true, tint: 0.62, font: '', speed: 'normal',
  scrollTitles: true, albumColour: true, appsOn: 'everywhere', reserveSpace: true, barSpace: 6, middleClickCloses: false, labels: true, badges: true, diskShows: 'free', hiddenApps: [],
  focusMinutes: 25, searchEngine: 'google', searchBrowser: '', searchWindow: 'medium', findFiles: true, recentFiles: true, recentApps: true, lyrics: true, allApps: true, doNotDisturb: false, alertsInPill: true, alertsFull: true, hideBanners: false, alertSeconds: 6, quietHours: false, quietFrom: 22 * 60, quietTo: 7 * 60,
  loginCodes: true, screenshots: true, agents: 'off', muted: [], players: [], playersOff: [], sitesOff: [], aiClaude: true, aiCodex: true, aiT3: true, aiSources: [], aiDetail: 'rings', aiCount: 'left',
  aiLimit: 'fullest', aiWarn: true, town: null, units: 'celsius', calendars: [], github: '',
  downloadSources: ['steam', 'epic', 'ea', 'ubisoft', 'battle-net', 'gog', 'store', 'browsers'], downloadsTell: true, downloadsRing: false, downloadsOwn: [],
  notchOn: false, notchLyrics: true, notchShow: ['calls', 'voice', 'timer', 'agents', 'camera', 'downloads', 'music', 'events', 'messages', 'devices', 'charging', 'volume', 'brightness'],
  notchScreens: 'main', notchWhen: 'running', notchSeconds: 10, notchHover: true, notchAvoid: false, notchWithout: [], notchBarToo: false, notchGames: false, notchSmall: 'icons', notchLook: 'black', notchSize: 1, notchSmallSize: 1, musicBars: 'sound', notchSide: 'top', notchForm: 'auto', notchAlong: 0.5,
  desktopOn: false, lockOn: false, desktopIcons: 'show', desktopShown: 'always', desktopBlur: false, desktopIconsAfter: 30, idleHideWindows: true, idleHideBar: false, idleHidePointer: false, idleWakeClick: false, idleScreensOff: [],
  desktopItems: [
    card('title', false, 'top', 0, 1900, 'medium', 'plain'),
    card('clock', false, 'bottom-left', 1340, -1100, 'medium', 'dark'),
    card('power', false, 'bottom-left', 1040, -1340, 'small', 'plain'),
    card('todo', false, 'top-right', -1738, 3600, 'small', 'dark'),
    card('calendar', false, 'top-right', -800, 3600, 'small', 'dark'),
    card('note', false, 'top-right', -800, 5400, 'medium', 'dark'),
    card('weather', true, 'bottom-left', 500, -900, 'medium', 'dark'),
    card('calendar', true, 'bottom-right', -500, -900, 'medium', 'dark'),
  ],
};
