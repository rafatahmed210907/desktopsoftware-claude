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
];
