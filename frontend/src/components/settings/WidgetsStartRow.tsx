import { useEffect } from 'react';
import { useWidgetsStore } from '../../stores/widgetsStore';
import { Switch } from '../common/Switch';

/** Belongs to Windows and not to the settings file of the widgets. On from the moment they are turned on. */
export function WidgetsStartSwitch() {
  const { status, busy, refresh, setAutostart } = useWidgetsStore();
  const known = status !== null;
  useEffect(() => {
    if (!known) void refresh();
  }, [known, refresh]);
  return (
    <Switch
      label="Start the widgets with Windows" checked={status?.startWithWindows ?? false} disabled={!status?.available || busy !== null}
      onChange={() => void setAutostart(!status?.startWithWindows)}
    />
  );
}
