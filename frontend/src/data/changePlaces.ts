import { isHere } from '../components/app-shell/routes';
import type { ViewId } from '../types/models';

/** Where a change is to be seen: the page and, if it is one option there, the text of that. */
export interface ChangePlace {
  view: ViewId;
  spot?: string;
}

type Line = [starts: string, view: ViewId, spot?: string];

/**
 * The points of CHANGELOG.md that lead somewhere, by how they start. They are
 * kept here and not in the file itself, which is also read on GitHub. What
 * works by itself and has no page of its own is left out.
 */
export const CHANGE_PLACES: Record<string, Line[]> = {
  '1.6.5': [
    ['Motion island, asked for by RrfKey', 'widgetNotch', 'Parts of it'],
    ['Alt + Tab: a slider', 'widgetDesktop', 'Size of the windows'],
    ['Music bars', 'widgetLook', 'Music bars'],
    ['The download ring for other browsers', 'widgetBar', 'Ring around other browsers'],
    ['Start with Windows of the widgets', 'settings', 'Start the widgets with Windows'],
    ['Use the task manager of Windows is', 'widgetBar', 'Use the task manager of Windows'],
    ['Hide when idle for the keyboard', 'widgetDesktop', 'Keys and statistics on the screen'],
  ],
  '1.6.3': [
    ['Your language', 'settings', 'Language'],
    ['An editor for the widgets on the bar', 'widgetBar', 'Size, room and corners of each widget'],
    ['Arrange quick settings', 'widgetBar', 'Tiles of quick settings'],
    ['Scroll anywhere on the bar', 'widgetBar', 'Scroll to change the volume'],
    ['Repair Windows', 'driverTools'],
    ['Check a drive for errors', 'disks'],
    ['Hibernation, tasks that wake', 'power'],
    ['More tweaks', 'debloat'],
    ['Seconds for the clock on the bar', 'widgetBar', 'Show seconds'],
    ['Move to another PC', 'settings', 'Move to another PC'],
    ['Quiet hours', 'widgetAlerts', 'Quiet hours'],
    ['The panel of the performance overlay', 'overlay'],
    ['Lyrics in the motion island', 'widgetNotch'],
    ['The list of the widgets on the bar', 'widgetBar', 'Widgets on the bar'],
    ['Keys on the screen that stayed lit', 'keyboard'],
  ],
  '1.6.2': [
    ['A widget for the graphics card', 'widgetBar', 'Graphics card'],
    ['Which programs use the graphics card', 'widgetBar', 'Task Manager'],
    ['Long notifications open by themselves', 'widgetAlerts', 'Open long notifications'],
    ['Displays in quick settings', 'widgetInside', 'Displays'],
    ['Widgets at the edges', 'widgetBar', 'Widgets at the edges'],
    ['Earlier notifications in the motion island', 'widgetNotch', 'Notifications'],
    ['The task manager on the bar', 'widgetBar', 'Bars of the task manager'],
    ['The icons of programs in the background', 'widgetBar', 'Fold the icons in the background'],
    ['New options glow after an update', 'settings', 'Highlight new options'],
    ['Window glass is for the programs', 'widgetWindows', 'Which windows'],
    ['The performance overlay and the keys', 'overlay'],
    ['The browser engine goes ten seconds', 'settings', 'Close to tray'],
    ['The app writes its history', 'performance'],
    ['The app lets go of the last disk scan', 'analyzer'],
    ['Cleaning is much faster', 'cleaner'],
    ['The part for drivers', 'driverScan'],
    ['The motion island has the colour', 'widgetBar', 'Glass behind the whole bar'],
    ['The clock opens its own panel', 'widgetPanels', 'Home panel and calendar'],
    ['Bluetooth headphones and speakers', 'widgetInside', 'Bluetooth'],
    ['Turn off telemetry', 'debloat'],
    ['Notifications in the motion island', 'widgetNotch', 'Notifications'],
    ['OneDrive is in the disk scan', 'analyzer'],
    ['The Quarantine page', 'quarantine'],
    ['Debloat offers only', 'debloat'],
    ['Mica and Live glass', 'widgetLook', 'Glass'],
  ],
  '1.6.1': [
    ['A large player with lyrics', 'widgetPanels', 'Lyrics of the song'],
    ['A music button on the bar', 'widgetBar', 'Music'],
    ['Apps you used last come first', 'widgetPanels', 'Apps used last come first'],
    ['The motion island goes to any edge', 'widgetNotch', 'Edge of the screen'],
    ['A tall motion island', 'widgetNotch', 'Shape of the island'],
    ['Lyrics on the desktop', 'widgetDesktop', 'Cards on your wallpaper'],
    ['Take the pill and the clock off the bar', 'widgetBar', 'Widgets on the bar'],
    ['The clock has its own panel', 'widgetPanels', 'Home panel and calendar'],
    ['Choose which screens go idle', 'widgetDesktop', 'While you are away'],
    ['Keep the Start menu of Windows', 'widgetBar', 'Keep the Windows Start menu'],
    ['Your own icon on the Start button', 'widgetBar', 'App icons'],
    ['Much less memory in the tray', 'settings', 'Close to tray'],
    ['Faster deleting to the Recycle Bin', 'largefiles'],
  ],
  '1.6.0': [
    ['Motion island', 'widgetNotch', 'Motion island'],
    ['A calm screen while you are away', 'widgetDesktop', 'While you are away'],
    ['Widgets on the desktop', 'widgetDesktop', 'Widgets on the desktop'],
    ['The same on the lock screen', 'widgetDesktop', 'On the lock screen, too'],
    ['Combined widgets', 'widgetBar', 'Combined widgets'],
    ['Steam on the bar', 'widgetBar', 'Steam'],
    ['Downloads on the bar', 'widgetBar', 'Downloads'],
    ['Download ring around your browser', 'widgetBar', 'Download ring around your browser'],
    ['Voice chat on the bar', 'widgetBar', 'Voice chat'],
    ['A search button on the bar', 'widgetBar', 'Search button'],
    ['Two new styles for Alt + Tab', 'widgetDesktop', 'Alt + Tab'],
    ['Keyboard on the screen', 'keyboard'],
    ['Overlay on the monitor you want', 'overlay'],
    ['Display colours', 'displayColor'],
    ['Colour of the bar', 'widgetBar', 'Glass behind the whole bar'],
  ],
};

/** Where to see this change. Nothing for one that has no place, or none in this edition. */
export function placeOfChange(version: string, change: string): ChangePlace | null {
  const line = CHANGE_PLACES[version]?.find(([starts]) => change.startsWith(starts));
  if (!line || !isHere(line[1])) return null;
  const [, view, spot] = line;
  return spot ? { view, spot } : { view };
}
