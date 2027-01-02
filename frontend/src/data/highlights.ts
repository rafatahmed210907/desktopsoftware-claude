import { STORE } from '../lib/edition';
import type { ViewId } from '../types/models';

/**
 * What a version has added that people can switch on or use, newest version
 * last. After an update each of them is marked until somebody points at it or
 * uses it (stores/highlights.ts, components/ui/NewMark.tsx): on the section it is in, on its page in the sidebar,
 * and on itself.
 */
export interface Highlight {
  /** For good: it is what is remembered as seen. */
  id: string;
  /** The version that brought it. */
  version: string;
  view: ViewId;
  /** The name it has on that page. */
  title: string;
}

export const HIGHLIGHTS: Highlight[] = [
  { id: 'atEdges', version: '1.6.2', view: 'widgetBar', title: 'Widgets at the edges' },
  { id: 'gauges', version: '1.6.2', view: 'widgetBar', title: 'Bars of the task manager' },
  { id: 'gpu', version: '1.6.2', view: 'widgetBar', title: 'Graphics card' },
  { id: 'trayFolded', version: '1.6.2', view: 'widgetBar', title: 'Fold the icons in the background' },
  { id: 'alertsFull', version: '1.6.2', view: 'widgetAlerts', title: 'Open long notifications' },
  { id: 'tool-bluetooth', version: '1.6.2', view: 'widgetInside', title: 'Bluetooth' },
  { id: 'tool-displays', version: '1.6.2', view: 'widgetInside', title: 'Displays' },
  { id: 'highlightNew', version: '1.6.2', view: 'settings', title: 'Highlight new options' },
  { id: 'language', version: '1.6.3', view: 'settings', title: 'Language' },
  { id: 'transfer', version: '1.6.3', view: 'settings', title: 'Move to another PC' },
  { id: 'forms', version: '1.6.3', view: 'widgetBar', title: 'Size, room and corners of each widget' },
  { id: 'quickTiles', version: '1.6.3', view: 'widgetBar', title: 'Tiles of quick settings' },
  { id: 'wheelVolume', version: '1.6.3', view: 'widgetBar', title: 'Scroll to change the volume' },
  { id: 'clockSeconds', version: '1.6.3', view: 'widgetBar', title: 'Show seconds' },
  { id: 'quietHours', version: '1.6.3', view: 'widgetAlerts', title: 'Quiet hours' },
  { id: 'windowsChecks', version: '1.6.3', view: 'disks', title: 'Memory test and memory integrity' },
  // The Store edition has none of these.
  ...(STORE ? [] : [
    { id: 'repairWindows', version: '1.6.3', view: 'driverTools', title: 'Repair Windows' },
    { id: 'sleep', version: '1.6.3', view: 'power', title: 'Hibernation and tasks that wake the PC' },
  ] satisfies Highlight[]),
  { id: 'heat', version: '1.6.4', view: 'widgetBar', title: 'Temperature' },
  { id: 'barSides', version: '1.6.4', view: 'widgetBar', title: 'Left, middle or right' },
  { id: 'barPeek', version: '1.6.4', view: 'widgetBar', title: 'Show a window while pointing at its picture' },
  ...(STORE ? [] : [{ id: 'hideBanners', version: '1.6.4', view: 'widgetAlerts', title: 'Hide the banners of Windows' } as const]),
  { id: 'onePanel', version: '1.6.4', view: 'widgetBar', title: 'One panel for everything' },
  { id: 'greetEvery', version: '1.6.4', view: 'widgetBar', title: 'Every so many minutes' },
  { id: 'holdEdge', version: '1.6.4', view: 'widgetBar', title: 'Keep the mouse off the bottom edge' },
  { id: 'trayShows', version: '1.6.4', view: 'widgetBar', title: 'Tray icons on the bar' },
  { id: 'netOpensAll', version: '1.6.4', view: 'widgetBar', title: 'Network icon opens all of quick settings' },
  { id: 'soundOpensAll', version: '1.6.4', view: 'widgetBar', title: 'Volume icon opens all of quick settings' },
  { id: 'idleHideWindows', version: '1.6.4', view: 'widgetDesktop', title: 'Hide open windows' },
  { id: 'idleHideBar', version: '1.6.4', view: 'widgetDesktop', title: 'Hide the bar' },
  { id: 'idleHidePointer', version: '1.6.4', view: 'widgetDesktop', title: 'Hide the mouse pointer' },
  { id: 'idleWakeClick', version: '1.6.4', view: 'widgetDesktop', title: 'Wake only by a click or a key' },
  { id: 'windowsTaskManager', version: '1.6.4', view: 'widgetBar', title: 'Use the task manager of Windows' },
  { id: 'musicBars', version: '1.6.5', view: 'widgetLook', title: 'Music bars' },
  { id: 'downloadsOwn', version: '1.6.5', view: 'widgetBar', title: 'Ring around other browsers' },
  { id: 'switcherSize', version: '1.6.5', view: 'widgetDesktop', title: 'Size of the windows' },
  { id: 'notchWithout', version: '1.6.5', view: 'widgetNotch', title: 'Parts of it' },
  { id: 'widgetsStart', version: '1.6.5', view: 'settings', title: 'Start the widgets with Windows' },
  { id: 'barSpace', version: '1.6.5', view: 'widgetBar', title: 'Space above and below the widgets' },
  { id: 'playersOff', version: '1.6.5', view: 'widgetPanels', title: 'Apps in the music' },
  { id: 'notchAvoid', version: '1.6.5', view: 'widgetNotch', title: 'Out of the way of the pointer' },
  { id: 'notchSmallSize', version: '1.6.5', view: 'widgetNotch', title: 'Size of the small pill' },
];
