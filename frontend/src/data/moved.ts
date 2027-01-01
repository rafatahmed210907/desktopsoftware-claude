import type { ViewId } from '../types/models';
import type { ChangePlace } from './changePlaces';

/**
 * What has another place since a version. People look for it where it was, so
 * that page says where it is now (components/ui/MovedHere.tsx), and so does the
 * changelog of that version.
 */
export interface Moved {
  /** For good: it is what is remembered as seen. */
  id: string;
  version: string;
  /** What it was called where it was. */
  title: string;
  from: ViewId;
  to: ChangePlace;
}

export const MOVED: Moved[] = [
  { id: 'widgets-start', version: '1.6.5', title: 'Start with Windows', from: 'widgetKeys', to: { view: 'settings', spot: 'Start the widgets with Windows' } },
  { id: 'task-manager', version: '1.6.5', title: 'Use the task manager of Windows', from: 'widgetKeys', to: { view: 'widgetBar', spot: 'Use the task manager of Windows' } },
  { id: 'keys-idle', version: '1.6.5', title: 'Hide when idle', from: 'keyboard', to: { view: 'widgetDesktop', spot: 'Keys and statistics on the screen' } },
  { id: 'statistics-idle', version: '1.6.5', title: 'Hide when idle', from: 'overlay', to: { view: 'widgetDesktop', spot: 'Keys and statistics on the screen' } },
];

export const movedIn = (version: string) => MOVED.filter((item) => item.version === version);
