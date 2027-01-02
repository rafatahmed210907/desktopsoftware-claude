import { STORE } from '../../lib/edition';
import type { ViewId } from '../../types/models';
import type { WidgetOptions } from '../../types/widgets';
import { ACTIVITIES, NOTCH_PIECES, GLASS_APPS, ISLANDS, PANELS } from './catalog';
import { same } from '../../lib/same';
import { KINDS, startOver } from './desk';

/*
 * Every option of the widgets, once: where it is, what it is called and what
 * kind of control it has. The pages, the search of the app, Undo and "Back to
 * default" all read this list, so none of them can forget an option
 * (settings.test.ts checks that).
 */

export type OptionKey = keyof WidgetOptions;
type KeysOf<V> = { [K in OptionKey]: WidgetOptions[K] extends V ? K : never }[OptionKey];

/** Controls that are more than a switch, a choice or a slider (SettingControl.tsx). */
export type OwnControl =
  | 'idleOverlays' | 'accent' | 'barColour' | 'startIcon' | 'idleLyrics' | 'language' | 'name' | 'font' | 'github' | 'town' | 'calendars' | 'aiSources' | 'hiddenApps' | 'muted' | 'players'
  | 'gauges' | 'barSides' | 'quickTiles' | 'notchLyrics' | 'searchBrowser' | 'screens' | 'idleScreens' | 'lockScreenPlace' | 'islands' | 'desk' | 'downloadSources' | 'glassNamed' | 'glassWindows' | 'glassPrograms' | 'downloadsOwn' | 'notchPieces' | 'switcherStyle' | 'activities' | 'tryNotch' | 'groups' | 'forms';

export type Control =
  | { kind: 'toggle'; key: KeysOf<boolean> }
  | { kind: 'choice'; key: KeysOf<string | number>; choices: [value: string | number, label: string][] }
  | { kind: 'slider'; key: KeysOf<number>; min: number; max: number; step: number; unit: 'percent' | 'pixels' | 'share' | 'seconds' | 'minutes' | 'time' | 'points' }
  | { kind: 'own'; id: OwnControl };

/** What an option depends on. Without it the control is shown, but can't be used. */
export interface Need {
  ok: (options: WidgetOptions) => boolean;
  text: string;
  /** One click that makes it work, when that is not right above it. */
  fix?: { label: string; patch: Partial<WidgetOptions> };
}

export interface Setting {
  title: string;
  hint?: string;
  /** Instead of `hint`, for a choice: what the chosen value does. */
  hints?: Record<string, string>;
  /** Other words people may look for. */
  words?: string;
  /** What it changes. Empty only for what belongs to Windows and not to the settings of the widgets. */
  keys: OptionKey[];
  control: Control;
  needs?: Need;
  /** The control stands below the text and takes the whole width. */
  wide?: boolean;
}

export interface SettingGroup {
  title: string;
  hint?: string;
  settings: Setting[];
  /** A card over the whole width. */
  wide?: boolean;
}

export interface SettingPage {
  view: ViewId;
  groups: SettingGroup[];
}

type More = Pick<Setting, 'hint' | 'hints' | 'words' | 'needs'>;

const toggle = (key: KeysOf<boolean>, title: string, more: More = {}): Setting => ({ title, keys: [key], control: { kind: 'toggle', key }, ...more });
const choose = <K extends KeysOf<string | number>>(key: K, title: string, choices: [WidgetOptions[K] & (string | number), string][], more: More = {}): Setting => ({
  title, keys: [key], control: { kind: 'choice', key, choices }, ...more,
});
const slide = (key: KeysOf<number>, title: string, [min, max, step]: [number, number, number], unit: 'percent' | 'pixels' | 'share' | 'seconds' | 'minutes' | 'time' | 'points', more: More = {}): Setting => ({
  title, keys: [key], control: { kind: 'slider', key, min, max, step, unit }, ...more,
});
const own = (id: OwnControl, keys: OptionKey[], title: string, more: Omit<Setting, 'title' | 'keys' | 'control'> = {}): Setting => ({ title, keys, control: { kind: 'own', id }, ...more });

const GLASS: Need = { ok: ({ glass }) => glass !== 'solid', text: 'Only while the widgets have glass.' };
const SHADOW: Need = { ok: ({ shadow }) => shadow, text: 'The shadow is off.' };
const QUIET: Need = { ok: ({ quietHours }) => quietHours, text: 'Quiet hours are off.', fix: { label: 'Switch on', patch: { quietHours: true } } };
const NOTE_ISLAND: Need = { ok: ({ noteIsland }) => noteIsland, text: 'Only for notifications at the top of the screen.' };
const GREETS: Need = { ok: ({ onePanel, showPill, notchOn }) => onePanel || !showPill || notchOn, text: 'The greeting needs a place: one panel for everything, no pill on the bar, or the motion island.', fix: { label: 'One panel for everything', patch: { onePanel: true } } };
const NOTCH: Need = { ok: ({ notchOn }) => notchOn, text: 'The motion island is off. Its switch is at the top of this page.' };
const IN_PILL: Need = { ok: ({ alertsInPill, noteIsland }) => alertsInPill || noteIsland, text: 'Notifications are not shown at all now.', fix: { label: 'Show them', patch: { alertsInPill: true } } };
/** 16:29 or 4:29 PM; also beside the clock card in the editor. */
export const CLOCKS: [WidgetOptions['clock'], string][] = [['auto', 'Automatic'], ['h24', '24-hour'], ['h12', '12-hour']];

const WHEEL: Need = { ok: ({ wheelVolume }) => wheelVolume, text: 'Scrolling for the volume is off.', fix: { label: 'Switch on', patch: { wheelVolume: true } } };
const ALT_TAB: Need = { ok: ({ altTab }) => altTab, text: 'Windows has its own switcher now.', fix: { label: 'Use this one', patch: { altTab: true } } };
const AI: Need = { ok: ({ islands }) => islands.includes('ai'), text: 'AI limits are not on the bar. You switch them on under Bar.' };

export const SETTING_PAGES: SettingPage[] = [
  {
    view: 'widgetBar',
    groups: [
      {
        title: 'Widgets on the bar', hint: 'From left to right. You can also drag them on the bar itself.', wide: true,
        settings: [
          own('forms', ['forms'], 'Size, room and corners of each widget', { hint: 'Click a widget in the picture above, or the sliders beside its name.', wide: true, words: 'editor customize customise style padding spacing margin gap radius rounded square corner bigger smaller cramped taskbar' }),
          own('islands', ['islands', 'shrink', 'showPill', 'showWeather', 'showQuick', 'showClock'], 'Widgets on the bar', { wide: true, words: 'islands order add remove hide greeting good morning pill clock date weather battery wifi disks memory processor network github screen time wallpaper tray show desktop task manager batteries voice chat discord call music song cover search button browser make room fit shrink' })],
      },
      {
        title: 'One panel and greeting', hint: 'Less on the bar: everything behind the clock, and your greeting only now and then.',
        settings: [
          toggle('onePanel', 'One panel for everything', {
            hint: 'The clock opens music, timer, kept things, to-dos, calendar and notifications together. The greeting leaves the bar, and Start grows out of the apps.', words: 'consolidate merge calendar status pill greeting home clock unified',
            needs: { ok: ({ showClock }) => showClock, text: 'The clock is not on the bar.', fix: { label: 'Show the clock', patch: { showClock: true } } },
          }),
          slide('greetEvery', 'Every so many minutes', [0, 240, 5], 'minutes', { hint: 'Your greeting takes the place of the clock for a moment, or of the time in the motion island when that is on. 0: never.', words: 'greeting good morning evening hello interval periodic', needs: GREETS }),
          slide('greetFor', 'How long it stays', [2, 60, 1], 'seconds', { words: 'greeting duration', needs: GREETS }),
          toggle('greetHover', 'Also when the mouse comes to the bar', { hint: 'At most once a minute, and never while you point at the clock.', words: 'greeting hover pointer', needs: GREETS }),
          toggle('greetBack', 'Also when the bar comes back', { hint: 'For a bar that hides by itself.', words: 'greeting always hide reappear', needs: GREETS }),
        ],
      },
      {
        title: 'Combined widgets', hint: 'Several widgets in one pill, each its own section. Click one to open it, and the next one slides in.', wide: true,
        settings: [
          toggle('combine', 'Combine widgets', { words: 'group merge join one pill sections together' }),
          own('groups', ['groups'], 'Which widgets', { hint: 'A widget can be in one pill only.', wide: true, words: 'combine group merge join pill sections', needs: { ok: ({ combine }) => combine, text: 'Switch on Combine widgets first.' } }),
        ],
      },
      {
        title: 'Downloads', hint: 'The ring works by itself. The rest is for the Downloads widget, while it is on the bar.',
        settings: [
          toggle('downloadsRing', 'Download ring around your browser', { hint: 'Its icon on the bar gets a ring that fills with the download, then says 100%. For Edge, Chrome, Brave, Opera and Firefox, with files in your Downloads folder. The size is read from the browser’s list of running downloads, never from your history.', words: 'progress circle percent edge chrome firefox brave opera file' }),
          own('downloadsOwn', ['downloadsOwn'], 'Ring around other browsers', { wide: true, words: 'progress circle percent vivaldi opera gx librewolf zen waterfox thorium custom program exe add' }),
          toggle('downloadsTell', 'Say when a download is ready', { words: 'finished done notification game steam' }),
          own('downloadSources', ['downloadSources'], 'Where to look', { wide: true, words: 'downloads steam epic ea ubisoft battle.net gog microsoft store xbox browser edge chrome firefox game' }),
        ],
      },
      {
        title: 'Place',
        settings: [
          choose('edge', 'Place on the screen', [['bottom', 'Bottom'], ['top', 'Top']], { words: 'position edge' }),
          choose('hide', 'Hide by itself', [['never', 'Never'], ['covered', 'When covered'], ['always', 'Always']], {
            hints: { never: 'The bar is always there.', covered: 'It leaves when a window needs its place. Touch the edge of the screen to bring it back.', always: 'It comes when you touch the edge of the screen.' }, words: 'autohide auto-hide taskbar',
          }),
          toggle('holdEdge', 'Keep the mouse off the bottom edge', { hint: 'When you also use another taskbar program, its bar can come out there and cover this one. The mouse then stops a few pixels above the edge. Not while the bar hides by itself, nor in games and films.', words: 'winrust another second taskbar topbar overlap cover cursor pointer edge' }),
          slide('barSpace', 'Space above and below the widgets', [0, 24, 1], 'pixels', { hint: 'Between the widgets and the edge of the screen, and as much on their other side.', words: 'height of the bar vertical gap margin distance padding taller thin' }),
          toggle('reserveSpace', 'Keep space for the bar', {
            hint: 'Maximised windows end where it begins.', words: 'maximised windows reserve overlap',
            needs: { ok: ({ hide }) => hide === 'never', text: 'Only for a bar that never hides.', fix: { label: 'Never hide it', patch: { hide: 'never' } } },
          }),
          toggle('appsInMiddle', 'Keep the apps in the middle', { hint: 'Always in the middle of the screen. When one side is full, the widgets at its end move to the other side. Off: everything stands in the middle as one row.', words: 'whole row centre center align balance taskbar icons' }),
          toggle('atEdges', 'Widgets at the edges', { hint: 'The apps and the greeting stay in the middle. The other widgets move to the left and the right edge, like on the Windows taskbar.', words: 'snap left right corner spread taskbar islands side' }),
          own('barSides', ['barSides'], 'Left, middle or right', { wide: true, hint: 'Where each widget stands. Without a choice it stays on the side it has now.', words: 'position align left right corner start menu apps taskbar move side', needs: { ok: ({ atEdges }) => atEdges, text: 'Switch on Widgets at the edges first.', fix: { label: 'Switch on', patch: { atEdges: true } } } }),
        ],
      },
      {
        title: 'Screens', hint: 'The other screens keep the Windows taskbar.',
        settings: [
          own('screens', ['allScreens', 'screensOff'], 'Screens with the bar', { wide: true, words: 'monitor display second every multiple choose taskbar' }),
          choose('appsOn', 'Open apps on each screen', [['everywhere', 'All'], ['main-and-own', 'All on main'], ['own', 'Only its own']], {
            words: 'monitor display windows', needs: { ok: ({ allScreens }) => allScreens, text: 'Only with the bar on more than one screen.' },
          }),
        ],
      },
      {
        title: 'App icons',
        settings: [
          toggle('windowsStart', 'Keep the Windows Start menu', { hint: 'The Start button and the Windows key open the menu of Windows. Searching with Win + S and the other shortcuts stay with the widgets.', words: 'default native original start menu windows key button' }),
          own('startIcon', ['startIcon'], 'Icon of the Start button', { hint: 'One of these, or any picture from your PC. You can also change it with a right-click on the bar.', words: 'start menu logo symbol picture change custom windows smooth' }),
          slide('iconSize', 'Size of the icons', [16, 32, 1], 'pixels', { words: 'app icons bigger smaller' }),
          toggle('barPeek', 'Show a window while pointing at its picture', { hint: 'Point at an app, then at one of the small pictures: that window appears in its place, also when it is minimised.', words: 'aero peek preview thumbnail hover full size' }),
          toggle('magnify', 'Icons grow under the pointer', { words: 'magnify zoom dock mac hover' }),
          toggle('labels', 'Show names while pointing', { words: 'tooltip label' }),
          toggle('badges', 'Badges on the icons', { hint: 'Unread messages, and how far a copy or a download is, as the programs tell it.', words: 'number dot count progress unread' }),
          toggle('middleClickCloses', 'Middle-click to close an app', { hint: 'Closes all its windows instead of opening a new one.', words: 'mouse wheel' }),
          own('hiddenApps', ['hiddenApps'], 'Hidden from the bar', { hint: 'You hide an app with a right-click on it. Remove it here to show it again.', wide: true, words: 'apps' }),
        ],
      },
      {
        title: 'Glass behind the whole bar', hint: 'A strip of glass from one side of the screen to the other. The widgets lie on it.',
        settings: [
          choose('barGlass', 'When it is there', [['maximised', 'Maximised'], ['open', 'Window open'], ['always', 'Always'], ['never', 'Never']], {
            hints: { maximised: 'While an app is maximised.', open: 'While any window is open on that screen.', always: 'Always, like the taskbar of Windows.', never: 'Only the widgets themselves are glass.' },
            words: 'background of the bar blur taskbar strip',
          }),
          slide('barGlassStrength', 'How strong it is', [0.15, 1, 0.01], 'percent', {
            hint: 'Less lets more of the wallpaper through.', words: 'glass behind the bar opacity transparency',
            needs: { ok: ({ barGlass }) => barGlass !== 'never', text: 'There is no glass behind the bar now.' },
          }),
          own('barColour', ['barColour'], 'Colour of the bar', {
            wide: true, hint: 'Like the app takes the colour the window has right beside the bar, so both look like one.', words: 'taskbar color picker match app dark light own background',
            needs: { ok: ({ barGlass }) => barGlass !== 'never', text: 'There is no glass behind the bar now.' },
          }),
          slide('barColourStrength', 'How much colour', [0, 1, 0.01], 'percent', {
            hint: 'Less is clearer and lets the blurred wallpaper through.', words: 'bar taskbar color opacity transparency clear blur',
            needs: { ok: ({ barGlass, barColour }) => barGlass !== 'never' && barColour !== '', text: 'Only for a colour of the app or your own.' },
          }),
        ],
      },
      {
        title: 'Volume with the mouse', hint: 'Turn the wheel over the bar, or click the volume icon with the wheel.',
        settings: [
          toggle('wheelVolume', 'Scroll to change the volume', { hint: 'Off: the mouse wheel changes nothing on the bar and on the motion island.', words: 'mouse wheel sound louder quieter taskbar volume control' }),
          toggle('wheelEverywhere', 'Anywhere on the bar', { hint: 'Off: only over the greeting and the clock.', words: 'mouse wheel scroll volume sound whole taskbar', needs: WHEEL }),
          slide('wheelStep', 'Volume for each notch of the wheel', [1, 10, 1], 'points', { words: 'mouse wheel sound scroll step percent', needs: WHEEL }),
          toggle('wheelCtrl', 'Scroll only while Ctrl is held', { hint: 'So that the wheel changes nothing by accident.', words: 'mouse wheel volume sound modifier key', needs: WHEEL }),
          toggle('middleMutes', 'Middle click on the volume icon mutes', { hint: 'The icon beside the clock. Once more brings the sound back.', words: 'mouse wheel button mute sound off' }),
        ],
      },
      {
        title: 'More',
        settings: [
          choose('trayShows', 'Tray icons on the bar', [['pins', 'Pinned'], ['arrow', 'With an arrow'], ['pill', 'Only the arrow']], {
            hints: {
              pins: 'The icons you have pinned. On a small screen they fold into one button by themselves.',
              arrow: 'The pinned icons stay, and an arrow opens the others, like on the Windows taskbar.',
              pill: 'One small button with their number. A click shows all of them.',
            },
            words: 'fold collapse hide hidden group systray notification area background icons space narrow chevron up arrow pins show overflow',
          }),
          toggle('trayAuto', 'Show new tray icons by themselves', { hint: 'Those you switch off in quick settings stay off.', words: 'background automatic pin notification area systray' }),
          toggle('trayFolded', 'Fold the icons in the background', { hint: 'Quick settings show only how many there are. The arrow beside them does the same.', words: 'minimise minimize hide collapse tray apps list quick settings win a' }),
          toggle('windowsTaskManager', 'Use the task manager of Windows', { hint: 'The bar, the search and the System card open it instead of the one of the widgets. If another program has taken its place, that one opens.', words: 'taskmgr original default system informer process explorer replace' }),
          own('gauges', ['gauges'], 'Bars of the task manager', { wide: true, hint: 'What the Task Manager widget shows on the bar, from left to right.', words: 'gpu graphics cpu processor memory ram disk order reorder task manager widget', needs: { ok: ({ islands }) => islands.includes('task-manager'), text: 'The task manager is not on the bar. You switch it on above.' } }),
          toggle('clockSeconds', 'Show seconds', { hint: 'On the clock of the bar.', words: 'clock time seconds bar taskbar', needs: { ok: ({ showClock }) => showClock, text: 'The clock is not on the bar now.' } }),
          toggle('netOpensAll', 'Network icon opens all of quick settings', { hint: 'Off: it opens the list of networks. Win + A always opens all of it.', words: 'wifi internet flyout panel click clock win a' }),
          toggle('soundOpensAll', 'Volume icon opens all of quick settings', { hint: 'Off: it opens the sound page.', words: 'speaker audio flyout panel click clock win a' }),
          own('quickTiles', ['quickTiles', 'quickTilesOff'], 'Tiles of quick settings', { wide: true, hint: 'The first four are large. A right click on a tile, or the pencil in quick settings, does the same. Power needs a battery, and the keyboard more than one language in Windows.', words: 'rearrange order move big large tiles wifi bluetooth displays power keyboard language win a control center' }),
          toggle('floatingPanels', 'Floating panels', { hint: 'Panels open above the bar, so nothing on it moves.', words: 'popover' }),
          choose('diskShows', 'On the disk widget', [['free', 'Free space'], ['activity', 'Activity']], {
            words: 'disks', needs: { ok: ({ islands }) => islands.includes('disk'), text: 'Disks are not on the bar now.' },
          }),
        ],
      },
    ],
  },
  {
    view: 'widgetLook',
    groups: [
      {
        title: 'Colour',
        settings: [
          choose('theme', 'Theme', [['auto', 'Like Windows'], ['dark', 'Dark'], ['light', 'Light']], { words: 'dark light mode colours' }),
          own('accent', ['accent'], 'Accent', { wide: true, hint: 'The colour of buttons and charts. Wallpaper takes the one you see most in your picture and follows it when it changes.', words: 'colour color highlight match windows' }),
          toggle('albumColour', 'Colour from the album cover', { hint: 'While music plays, in the music card.', words: 'song cover' }),
        ],
      },
      {
        title: 'Glass and shadow',
        settings: [
          choose('glass', 'Glass', [['live', 'Live'], ['wallpaper', 'Wallpaper'], ['solid', 'Solid']], {
            hints: { live: 'Blurs the windows behind it. Windows 11 only.', wallpaper: 'Shows your blurred wallpaper. Easier on the graphics card and the battery.', solid: 'No transparency.' }, words: 'background transparent blur',
          }),
          slide('tint', 'Tint', [0.3, 0.95, 0.01], 'share', { hint: 'How strongly the glass is coloured, here and behind other windows. Less is clearer.', words: 'transparency opacity clear strength', needs: { ok: ({ glass }) => glass !== 'solid', text: 'Only for glass.' } }),
          toggle('shadow', 'Shadow', { hint: 'Soft shadow around the bar and the panels.', words: 'depth dark edge off' }),
          slide('shadowStrength', 'Strength of the shadow', [0, 1.5, 0.01], 'percent', { words: 'depth dark percent slider', needs: SHADOW }),
        ],
      },
      {
        title: 'Size and text',
        settings: [
          choose('size', 'Size of everything', [['small', 'Small'], ['normal', 'Normal'], ['large', 'Large'], ['larger', 'Larger']], { words: 'scale zoom' }),
          own('font', ['font'], 'Typeface', { hint: 'Name of an installed font; empty for the one of Windows.', words: 'font text' }),
        ],
      },
      {
        title: 'Movement', hint: 'Nothing moves while animations are off in Windows.',
        settings: [
          choose('motion', 'Style', [['springy', 'Springy'], ['calm', 'Calm']], { words: 'movement animation bounce' }),
          choose('speed', 'Speed', [['relaxed', 'Relaxed'], ['normal', 'Normal'], ['snappy', 'Snappy']], { words: 'movement animation fast slow' }),
          toggle('scrollTitles', 'Scroll long titles', { words: 'marquee song' }),
          choose('musicBars', 'Music bars', [['sound', 'By the sound'], ['animated', 'By themselves']], {
            hints: { sound: 'They follow what you hear. Only how loud it is gets used, and nothing is recorded.', animated: 'They move like in a music app, and nobody listens. That takes a little less of your processor.' }, words: 'realtime audio visualizer equalizer spectrum animation wave',
          }),
        ],
      },
    ],
  },
  {
    view: 'widgetWindows',
    groups: [
      {
        title: 'Which windows', hint: 'Only the background of their windows changes. Games, full-screen windows and programs running as administrator are left alone.',
        settings: [
          own('glassNamed', ['glassApps'], 'Programs of Windows and all others', { wide: true, needs: GLASS, words: 'windows with glass file explorer settings notepad calculator terminal menus transparent blur acrylic mica' }),
          own('glassWindows', ['glassAlso'], 'Apps that come with Windows', { wide: true, needs: GLASS, words: 'windows apps paint snipping tool photos store clock camera edge transparent blur background glass' }),
          own('glassPrograms', ['glassExcept'], 'Your own apps', {
            wide: true, words: 'which apps programs list exclude discord browser steam glass transparent blur',
            needs: { ok: ({ glassApps, glass }) => glass !== 'solid' && glassApps.includes('others'), text: 'Switch on “Every other app” above to choose single ones.' },
          }),
        ],
      },
      {
        title: 'How it looks',
        settings: [
          choose('glassText', 'Text on the glass', [['clear', 'Easy to read'], ['balanced', 'Balanced'], ['glass', 'More glass']], {
            hints: { clear: 'Text comes first; only a hint of the glass is left.', balanced: 'The window you use is a little clearer than the ones behind it.', glass: 'As much glass as possible. Grey text gets harder to read.' },
            words: 'readable contrast font clear', needs: GLASS,
          }),
          choose('glassBehind', 'What shines through', [['wallpaper', 'Wallpaper'], ['live', 'Live']], {
            hints: { wallpaper: 'Your blurred wallpaper. Light and smooth on every PC.', live: 'Whatever is behind the window, blurred live. Needs more of the graphics card.' }, words: 'glass lag smooth performance', needs: GLASS,
          }),
          toggle('glassMotion', 'Springy opening', { hint: 'New windows spring up like the panels of the bar. This moves the windows of other programs, which can stutter in large ones.', words: 'animation window explorer', needs: GLASS }),
        ],
      },
    ],
  },
  {
    view: 'widgetDesktop',
    groups: [
      {
        title: 'While you are away', hint: 'What comes and goes when nobody touches the mouse or a key. Shortcuts are only hidden, never moved: they come back exactly where you put them.', wide: true,
        settings: [
          choose('desktopIcons', 'Icons of Windows on your desktop', [['show', 'Always shown'], ['idle', 'Hidden when idle'], ['hide', 'Always hidden']], {
            hints: { show: 'As Windows has them.', idle: 'They fade away while you do nothing, and are back at the first touch of the mouse or a key.', hide: 'Until you choose something else here, or switch the widgets off.' },
            words: 'shortcuts hide clean empty wallpaper auto fade positions show desktop idle',
          }),
          choose('desktopShown', 'Widgets on your desktop', [['always', 'Always there'], ['idle', 'Only when idle']], {
            hints: { always: 'Behind all windows, as long as they are switched on.', idle: 'They come by themselves while you do nothing, and vanish at the first movement of the mouse.' },
            words: 'cards screensaver come appear vanish idle clock away',
            needs: { ok: ({ desktopOn }) => desktopOn, text: 'Widgets on the desktop are off.', fix: { label: 'Switch on', patch: { desktopOn: true } } },
          }),
          toggle('desktopBlur', 'Blur the background', {
            hint: 'Everything behind them is blurred, so your widgets and the bar stand out, also over open windows. Not while a video is in sight, in a game or in full screen. Music does not count.', words: 'idle screensaver focus highlight dim wallpaper',
          }),
          toggle('idleHideWindows', 'Hide open windows', { hint: 'Only your wallpaper is left behind your widgets. Off: open windows shine through the blur.', words: 'idle apps programs away screensaver clean private blur', needs: { ok: ({ desktopBlur }) => desktopBlur, text: 'Needs Blur the background.', fix: { label: 'Switch on', patch: { desktopBlur: true } } } }),
          toggle('idleHideBar', 'Hide the bar', { hint: 'Only the background and your widgets are left. The bar comes back with you.', words: 'idle taskbar away screensaver clean' }),
          toggle('idleHidePointer', 'Hide the mouse pointer', { words: 'idle cursor arrow away screensaver' }),
          toggle('idleWakeClick', 'Wake only by a click or a key', { hint: 'A mouse that is only moved, for example by a bumped table, changes nothing.', words: 'idle mouse movement accident exit leave away screensaver' }),
          own('idleLyrics', [], 'Lyrics of the song', { hint: 'While music plays, its words are there in large letters. They come from lrclib.net, which gets title and artist. Move them or change their size under Your cards.', words: 'lyrics karaoke words song music idle away screensaver' }),
          own('idleOverlays', [], 'Keys and statistics on the screen', { wide: true, words: 'keyboard overlay performance fps hide idle away' }),
          slide('desktopIconsAfter', 'Idle after', [5, 600, 5], 'seconds', {
            hint: 'Without a key or the mouse for so long. One time for everything here.', words: 'icons shortcuts timer seconds minutes wait delay',
          }),
          own('idleScreens', ['idleScreensOff'], 'Screens that go idle', { wide: true, hint: 'All of them, or only those you pick. On the others you can go on watching a film.', words: 'monitor display second multiple both all only one choose away' }),
        ],
      },
      {
        title: 'Cards on your wallpaper', hint: 'They lie behind all windows. Nothing is measured or painted while you can’t see them.', wide: true,
        settings: [
          toggle('desktopOn', 'Widgets on the desktop', { hint: 'Clicks beside the cards reach your desktop icons as before.', words: 'cards wallpaper gadgets background' }),
          toggle('lockOn', 'On the lock screen, too', { hint: 'They become part of its picture, made anew each time you lock the PC. Yours is kept and comes back when you switch this off.', words: 'cards lockscreen sign in picture' }),
          own('lockScreenPlace', [], 'Where the lock screen is', { wide: true, words: 'monitor display second multiple lock main primary' }),
          own('desk', ['desktopItems'], 'Your cards', { wide: true, hint: 'Drag a card, or move it with the arrow keys. The X in its corner removes it. The pictures are painted by the widgets, with sample data.', words: 'arrange move add remove size style editor notes photo weekday title' }),
        ],
      },
      {
        title: 'Alt + Tab', hint: 'All styles show your windows live. Type to find one, Del closes it, Esc goes back.', wide: true,
        settings: [
          own('switcherStyle', ['switcherStyle'], 'Style of the window switcher', { wide: true, needs: ALT_TAB, words: 'alt tab grid flip 3d vista stack cover flow itab carousel animation perspective windows' }),
          slide('switcherSize', 'Size of the windows', [0.8, 2, 0.05], 'percent', {
            hint: 'For both 3D styles. Flip 3D grows less, because it needs room for the stack.', words: 'alt tab cover flow flip 3d larger bigger smaller scale',
            needs: { ok: ({ altTab, switcherStyle }) => altTab && switcherStyle !== 'grid', text: 'Only with Flip 3D or Cover flow.' },
          }),
          toggle('switcherReflections', 'Reflections on the floor', {
            hint: 'The windows of Cover flow shine in the floor below them.', words: 'alt tab cover flow mirror gloss shine',
            needs: { ok: ({ altTab, switcherStyle }) => altTab && switcherStyle === 'cover', text: 'Only with Cover flow.' },
          }),
        ],
      },
    ],
  },
  {
    view: 'widgetNotch',
    groups: [
      {
        title: 'On or off',
        settings: [
          toggle('notchOn', 'Motion island', { hint: 'A small black pill at an edge of the screen for what goes on right now. Two things share it, two more hang beside it, and with nothing to show it is gone. Click it, or rest the pointer on it, to open it.', words: 'notch iphone mac nook top live activities pill' }),
          own('tryNotch', [], 'Try it', { wide: true, hint: 'Shows a sample on your screen for a few seconds, also while the island is off.', words: 'motion island test sample preview call music download message' }),
        ],
      },
      {
        title: 'What it shows', hint: 'What you switch off here stays where it was before, on the bar or in the pill.',
        settings: [
          own('activities', ['notchShow'], 'Kinds of news', { wide: true, needs: NOTCH, words: 'motion island calls discord music downloads messages airpods battery timer agents' }),
          own('notchLyrics', ['notchLyrics'], 'Lyrics in the island', { needs: NOTCH, hint: 'While a song plays, the pill shows the line that is sung right now, and a click on it opens more of them. They come from lrclib.net, a free library, which gets title and artist. Not every song has them.', words: 'motion island lyrics words song music karaoke sync spotify youtube apple music' }),
          own('notchPieces', ['notchWithout'], 'Parts of it', { wide: true, needs: NOTCH, hint: 'What you switch off leaves no gap.', words: 'motion island hide bars wave visualizer artist player switch volume slider tabs earlier today history calendar settings gear bubbles remove declutter' }),
          toggle('notchBarToo', 'Keep it all on the bar, too', { hint: 'Otherwise it moves up from the bar and the pill while the island is on.', words: 'motion island both double', needs: NOTCH }),
        ],
      },
      {
        title: 'When and where',
        settings: [
          choose('notchWhen', 'When it is there', [['running', 'While something runs'], ['always', 'Always'], ['news', 'Only for news']], {
            hints: {
              running: 'It is there as long as something goes on, and gone when there is nothing.',
              always: 'It never leaves. With nothing going on it is a small pill with the time.',
              news: 'It comes when something begins or changes, such as a new song, a download, a message or headphones, then slides behind the edge. Rest the pointer there to see what still goes on.',
            },
            words: 'motion island hide auto stay permanent clock time notification', needs: NOTCH,
          }),
          choose('notchSide', 'Edge of the screen', [['top', 'Top'], ['left', 'Left'], ['right', 'Right'], ['bottom', 'Bottom']], { hint: 'You can also drag the island itself: it goes to the edge where you let it go. So it never has to cover the tabs or the close button of a window.', words: 'motion island move position place drag side border tabs close button cover', needs: NOTCH }),
          choose('notchForm', 'Shape of the island', [['auto', 'Automatic'], ['wide', 'Wide'], ['tall', 'Tall']], {
            hints: {
              auto: 'Tall at the left and the right edge, wide at the top and the bottom.',
              wide: 'Everything next to each other, at every edge.',
              tall: 'Everything one below the other, at every edge. Music and the day open as a tall card, too.',
            },
            words: 'motion island vertical horizontal upright tall wide shape form side', needs: NOTCH,
          }),
          slide('notchAlong', 'Place along that edge', [0, 1, 0.05], 'percent', { hint: 'From the left, or from above. 50 % is the middle.', words: 'motion island move position corner middle', needs: NOTCH }),
          slide('notchSeconds', 'How long it stays', [3, 60, 1], 'seconds', { hint: 'For news, and when it says something, such as a message. Another song is said for five seconds at most.', words: 'motion island seconds duration timeout hide after', needs: NOTCH }),
          choose('notchScreens', 'Screens with the island', [['main', 'Main screen'], ['active', 'Screen in use'], ['every', 'Every screen']], { words: 'motion island monitor display', needs: NOTCH }),
          toggle('notchHover', 'Come down for the pointer', { hint: 'Rest the pointer at the edge, where the island is, for a moment. It shows what goes on, your music, or the day.', words: 'motion island hover mouse edge', needs: NOTCH }),
          toggle('notchAvoid', 'Out of the way of the pointer', { hint: 'The small pill goes while the pointer is on it, so you can click what is under it, and comes back afterwards. To open it, rest the pointer at the edge.', words: 'motion island hide cover avoid mouse tabs', needs: NOTCH }),
          toggle('notchGames', 'Calls over full screen', { hint: 'Games and videos have the screen to themselves. With this on, incoming calls still show.', words: 'motion island fullscreen game video', needs: NOTCH }),
        ],
      },
      {
        title: 'How it looks',
        settings: [
          choose('notchSmall', 'What the pill shows', [['icons', 'Icons only'], ['text', 'Icons and text']], {
            hints: {
              icons: 'As small as can be: the cover, a ring, a dot. When something is new it grows for a moment and says what.',
              text: 'The name and a line below it, all the time.',
            },
            words: 'motion island small compact tiny shrink minimal title names text', needs: NOTCH,
          }),
          choose('notchLook', 'Background of the island', [['black', 'Black'], ['glass', 'Glass']], { hints: { black: 'Black, like the edge of the screen.', glass: 'The same glass as the bar and its panels.' }, words: 'motion island colour transparent', needs: NOTCH }),
          slide('notchSmallSize', 'Size of the small pill', [0.8, 1.4, 0.05], 'percent', { words: 'motion island bigger smaller scale compact', needs: NOTCH }),
          slide('notchSize', 'Size of what opens from it', [0.8, 1.4, 0.05], 'percent', { words: 'motion island bigger smaller scale card', needs: NOTCH }),
        ],
      },
    ],
  },
  {
    view: 'widgetPanels',
    groups: [
      { title: 'Home panel and calendar', hint: 'The pill opens music, timer, stash and to-do. The clock opens the calendar and notifications. If one of the two is off the bar, the other one opens everything.', settings: [
        ...PANELS.map(({ key, label, hint }) => toggle(key, label, { hint, words: 'home panel pill' })),
        toggle('lyrics', 'Lyrics of the song', { hint: 'In the large player, which opens from the music in the home panel or in the motion island. They come from lrclib.net, a free library, which gets title and artist. Not every song has them; for other videos the player has a button for the live captions of Windows.', words: 'lyrics words text song music karaoke captions subtitles spotify apple music youtube video' }),
        own('players', ['players', 'playersOff', 'sitesOff'], 'Apps in the music', { wide: true, hint: 'Whose music the widgets and the motion island show. An app gets into this list when it plays something for the first time.', words: 'media player source website browser youtube spotify chrome edge ignore hide block sound detect exclude' }),
        choose('focusMinutes', 'Length of a focus session', [[15, '15'], [25, '25'], [45, '45'], [60, '60'], [90, '90']], {
          hint: 'In minutes.', words: 'timer pomodoro', needs: { ok: ({ timer }) => timer, text: 'Timer and focus are not in the panel now.' },
        }),
      ] },
      {
        title: 'Start and search', hint: 'Opens with the Windows key or the first button of the apps.',
        settings: [
          choose('startAt', 'Start opens', [['apps', 'Apps'], ['pill', 'Pill'], ['left', 'Left'], ['middle', 'Middle'], ['right', 'Right']], {
            hints: { apps: 'Above the app icons.', pill: 'Out of the pill, or out of the apps where there is no pill.', left: 'At the left of the screen.', middle: 'In the middle of the screen.', right: 'At the right of the screen.' }, words: 'start menu position centre',
          }),
          toggle('allApps', 'Show all apps', { hint: 'Without them only the pinned ones; search still finds everything.', words: 'start list' }),
          toggle('recentApps', 'Apps used last come first', { hint: 'In Start and in the panel of the search button. The list stays on your PC.', words: 'start search recent recently used history' }),
          toggle('recentFiles', 'Show recent files', { words: 'start documents' }),
          toggle('findFiles', 'Find files', { hint: 'Uses the index Windows already keeps.', words: 'search index documents' }),
          choose('searchEngine', 'Search the web with', [['google', 'Google'], ['duck-duck-go', 'DuckDuckGo'], ['bing', 'Bing'], ['brave', 'Brave']], { words: 'engine browser internet' }),
          own('searchBrowser', ['searchBrowser'], 'Browser of the search button', { hint: 'The search button on the bar opens it in a small window for the web. Switch the button on under Bar.', words: 'search round button edge chrome firefox opera brave vivaldi small window' }),
          choose('searchWindow', 'Size of that window', [['small', 'Small'], ['medium', 'Medium'], ['large', 'Large'], ['full', 'Full']], { words: 'search browser window' }),
        ],
      },
    ],
  },
  {
    view: 'widgetAlerts',
    groups: [
      {
        title: 'Quiet',
        settings: [
          toggle('doNotDisturb', 'Do not disturb', { hint: 'New notifications wait quietly behind the clock. The same as Quiet in quick settings.', words: 'quiet silent focus' }),
          toggle('quietHours', 'Quiet hours', { hint: 'Do not disturb switches itself on between two times, every day. A night that runs past midnight is fine: end before start.', words: 'schedule night sleep automatic silent timetable bedtime dnd' }),
          slide('quietFrom', 'From', [0, 1410, 30], 'time', { needs: QUIET, words: 'quiet hours start begin night' }),
          slide('quietTo', 'Until', [0, 1410, 30], 'time', { needs: QUIET, words: 'quiet hours end morning' }),
          own('muted', ['muted'], 'Muted programs', { hint: 'You mute a program with a right-click on its notification behind the clock. Remove it here to hear from it again.', wide: true, words: 'silent block' }),
          // A package can't change this for other programs.
          ...(STORE ? [] : [toggle('hideBanners', 'Hide the banners of Windows', { hint: 'So that you see each notification only once. Alarms, reminders and calls keep their banner, because only its buttons can answer them. Everything is put back when the widgets end or you turn this off.', words: 'native duplicate twice double toast popup suppress clock alarm timer motion island' })]),
        ],
      },
      {
        title: 'In the pill',
        settings: [
          toggle('alertsInPill', 'Show them in the pill', { hint: 'New notifications appear in the middle of the bar.', words: 'banner' }),
          toggle('alertsFull', 'Open long notifications', { hint: 'So that you can read all of the text: in the pill, at the top of the screen and in the motion island. Long ones also stay a little longer.', words: 'expand full text whole read message cut off truncated' }),
          choose('alertSeconds', 'For how long', [[4, '4 s'], [6, '6 s'], [10, '10 s'], [20, '20 s']], { words: 'seconds time', needs: IN_PILL }),
          toggle('loginCodes', 'Offer login codes', { hint: 'A code from a message is one click from the clipboard.', words: 'otp 2fa verification' }),
          toggle('screenshots', 'Screenshots', { hint: 'They wait in the pill for a moment, to be dragged where you need them.', words: 'pill drag picture' }),
          choose('agents', 'Agents in T3 Code', [['off', 'Off'], ['needed', 'When needed'], ['all', 'Also when done']], { hint: 'Only if you use T3 Code.', words: 'ai' }),
        ],
      },
      {
        title: 'At the top of the screen',
        settings: [
          toggle('noteIsland', 'Notification island', { hint: 'Notifications glide in at the top of the screen instead of in the pill.', words: 'top dynamic toast banner message' }),
          choose('noteIslandOn', 'Show it on', [['main', 'Main screen'], ['active', 'Screen in use'], ['every', 'Every screen']], { words: 'notification monitor display', needs: NOTE_ISLAND }),
          choose('noteIslandSize', 'Size of the island', [['auto', 'Auto'], ['small', 'Small'], ['normal', 'Normal'], ['large', 'Large']], { words: 'notification', needs: NOTE_ISLAND }),
          choose('noteIslandSpeed', 'How fast it moves', [['fast', 'Fast'], ['smooth', 'Smooth'], ['slow', 'Very smooth']], { hint: 'To see one, open the widgets’ own window and press Send under Notifications.', words: 'notification animation speed test', needs: NOTE_ISLAND }),
        ],
      },
    ],
  },
  {
    view: 'widgetKeys',
    groups: [
      {
        title: 'What they take over', hint: 'Switch one off to get the Windows version back.',
        settings: [
          toggle('replaceTaskbar', 'Replace the Windows taskbar', { hint: 'It is hidden while the widgets run, and comes back when they end, also after a crash.', words: 'hide original' }),
          toggle('winKey', 'Windows key', { hint: 'Opens the new Start. Also Win with 1 to 9, A, B, N and S.', words: 'win start menu shortcut' }),
          toggle('altTab', 'Alt + Tab', { hint: 'The new window switcher, with live previews. You choose its style under Desktop & lock screen. Over programs that run as administrator, it needs this app running as administrator, too.', words: 'switcher window shortcut' }),
          toggle('volumeKeys', 'Volume keys', { hint: 'The pill shows the volume instead of the Windows bubble.', words: 'sound media bubble' }),
          toggle('clipboardKey', 'Win + V', {
            hint: 'The new list of what you copied, with pictures and a search.', words: 'clipboard history shortcut',
            needs: { ok: ({ clipboardHistory }) => clipboardHistory, text: 'They don’t remember what you copy now.', fix: { label: 'Remember it', patch: { clipboardHistory: true } } },
          }),
        ],
      },
      {
        title: 'Games',
        settings: [
          toggle('stepAside', 'Step aside for games', { hint: 'Hides the bar on the screen with a full-screen game.', words: 'fullscreen gaming hide' }),
        ],
      },
      {
        title: 'Privacy', hint: 'No account and no tracking. Weather, calendars and GitHub use the internet only once you set them up.',
        settings: [
          toggle('clipboardHistory', 'Remember what you copy', { hint: 'Texts and pictures you copy are kept in a folder on this PC and never sent anywhere. What password managers mark as private is left out.', words: 'clipboard history privacy' }),
          toggle('skipSecrets', 'Leave out keys and tokens', { hint: 'Text that looks like an access key or a private key is not kept.', words: 'secret api key password privacy', needs: { ok: ({ clipboardHistory }) => clipboardHistory, text: 'Nothing you copy is remembered.', fix: { label: 'Remember it', patch: { clipboardHistory: true } } } }),
        ],
      },
    ],
  },
  {
    view: 'widgetAccounts',
    groups: [
      {
        title: 'Weather',
        settings: [
          own('town', ['town'], 'Town', { wide: true, hint: 'The weather comes from Open-Meteo once you choose one. What you type here is sent there to find it.', words: 'weather city location place' }),
          choose('units', 'Units', [['celsius', '°C'], ['fahrenheit', '°F']], { words: 'weather temperature celsius fahrenheit' }),
        ],
      },
      {
        title: 'You and your region',
        settings: [
          own('name', ['name'], 'What to call you', { hint: 'Used when the pill greets you.', words: 'name greeting' }),
          own('language', ['language'], 'Language', { hint: '38 languages. In the newer ones a few texts are still English.', words: 'translation locale german french spanish bengali hindi dutch ukrainian greek' }),
          choose('clock', 'Time format', CLOCKS, { hint: 'Everywhere in the widgets: 16:29 or 4:29 PM. Automatic is as in Windows.', words: 'clock hours am pm' }),
          toggle('weekStartsMonday', 'Week starts on Monday', { words: 'calendar sunday' }),
        ],
      },
      {
        title: 'Calendars and GitHub',
        settings: [
          own('calendars', ['calendars'], 'Calendars', { wide: true, hint: 'The private .ics address from Google, Outlook or Apple.', words: 'events agenda google outlook apple' }),
          own('github', ['github'], 'GitHub', { hint: 'Shows the public contributions of this user.', words: 'activity user' }),
        ],
      },
      {
        title: 'AI limits',
        settings: [
          toggle('aiClaude', 'Claude', { hint: 'Reads what the Claude app and Claude Code write down on this PC, never your account.', words: 'ai limits' }),
          toggle('aiCodex', 'Codex', { hint: 'Reads what it writes down on this PC.', words: 'ai limits' }),
          toggle('aiT3', 'T3 Code', { hint: 'It knows the limits of all accounts you use in it.', words: 'ai limits' }),
          own('aiSources', ['aiSources'], 'Something else', { wide: true, hint: 'A JSON file or an https:// address with limits.', words: 'ai limits source' }),
          toggle('aiWarn', 'Tell me about my limits', { hint: 'When one is nearly used up, and when it is back.', words: 'ai warning' }),
          choose('aiDetail', 'How much to show', [['rings', 'Only rings'], ['numbers', 'Numbers'], ['names', 'Names too']], { hint: 'A click always shows everything.', words: 'ai limits', needs: AI }),
          choose('aiCount', 'Numbers and rings show', [['left', 'What is left'], ['used', 'What is used']], { words: 'ai limits', needs: AI }),
          choose('aiLimit', 'Which limit', [['fullest', 'The most used'], ['session', 'Session'], ['week', 'Week']], { words: 'ai limits', needs: AI }),
        ],
      },
    ],
  },
];

export const settingsOf = (view: ViewId): Setting[] => SETTING_PAGES.find((page) => page.view === view)?.groups.flatMap((group) => group.settings) ?? [];

/** What belongs to the user and not to the look: kept when everything goes back to default. */
export const PERSONAL: OptionKey[] = ['name', 'town', 'calendars', 'github', 'aiSources', 'muted', 'players', 'playersOff', 'sitesOff', 'hiddenApps', 'screensOff', 'idleScreensOff', 'glassExcept', 'glassAlso', 'clipboardHistory'];

/** Those of `keys` that are not as they come, with their default. */
export function toDefaults(options: WidgetOptions, defaults: WidgetOptions, keys: OptionKey[]): Partial<WidgetOptions> {
  // The cards go back to their places, but what the user has written stays.
  const target = { ...defaults, desktopItems: startOver(options.desktopItems, defaults.desktopItems) };
  return Object.fromEntries(keys.filter((key) => !PERSONAL.includes(key) && !same(options[key], target[key])).map((key) => [key, target[key]]));
}

/** "62 %", "26 px"; `share` counts from the least to the most. */
export function shownValue(value: number, { unit, min, max }: Pick<Extract<Control, { kind: 'slider' }>, 'unit' | 'min' | 'max'>): string {
  if (unit === 'pixels') return `${Math.round(value)} px`;
  if (unit === 'points') return `${Math.round(value)} %`;
  if (unit === 'time') return `${String(Math.floor(value / 60)).padStart(2, '0')}:${String(Math.round(value % 60)).padStart(2, '0')}`;
  if (unit === 'minutes') return `${Math.round(value)} min`;
  if (unit === 'seconds') return value >= 60 ? `${Math.floor(value / 60)} min${value % 60 ? ` ${Math.round(value % 60)} s` : ''}` : `${Math.round(value)} s`;
  return `${Math.round((unit === 'share' ? (value - min) / (max - min) : value) * 100)} %`;
}

/** One option for the search of the app. */
export interface FoundSetting {
  title: string;
  view: ViewId;
  words: string;
}

/** All options, and the parts of those that are a list, for the search. */
export const FOUND_SETTINGS: FoundSetting[] = [
  ...SETTING_PAGES.flatMap(({ view, groups }) => groups.flatMap((group) => group.settings.map(({ title, words = '', hint = '' }) => ({ title, view, words: `${words} ${group.title} ${hint}` })))),
  { title: 'Make room for all widgets', view: 'widgetBar', words: 'overlap overlapping full fit shrink smaller space too many' },
  ...ISLANDS.map(({ label, hint }) => ({ title: label, view: 'widgetBar' as const, words: `bar island widget ${hint}` })),
  ...ACTIVITIES.map(({ label, hint }) => ({ title: `Motion island: ${label}`, view: 'widgetNotch' as const, words: `notch top of the screen ${hint}` })),
  ...NOTCH_PIECES.map(({ label, hint }) => ({ title: label, view: 'widgetNotch' as const, words: `motion island part hide ${hint}` })),
  ...KINDS.map(({ label, hint }) => ({ title: `Card: ${label}`, view: 'widgetDesktop' as const, words: `desktop wallpaper lock screen widget ${hint}` })),
  ...GLASS_APPS.map(({ label, hint = '' }) => ({ title: label, view: 'widgetWindows' as const, words: `glass blur transparent background ${hint}` })),
];
