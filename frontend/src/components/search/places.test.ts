import { describe, expect, it } from 'vitest';
import type { ViewId } from '../../types/models';
import { PLACES } from './places';

const sources = import.meta.glob<string>(['../drivers/*.tsx', '../widgets/*.{ts,tsx}', '../settings/*.tsx', '../disks/*.tsx', '../power/*.tsx', '../displaycolor/*.{ts,tsx}', '../keyboard/*.tsx', '../../keyboard/*.tsx', '../../../../crates/core-drivers/src/components.rs'], {
  query: '?raw',
  import: 'default',
  eager: true,
});

/** The files that write the options of a page. */
const FILES: Partial<Record<ViewId, string[]>> = {
  driverScan: ['DriverScanPage.tsx', 'HardwareOverview.tsx', 'MakerUpdates.tsx'],
  programs: ['ProgramsPage.tsx', 'GearCard.tsx'],
  driverTools: ['DriverToolsPage.tsx', 'RepairWindowsCard.tsx'],
  disks: ['DriveTools.tsx', 'WindowsChecks.tsx'],
  power: ['SleepCards.tsx'],
  driverBackup: ['DriverBackupPage.tsx'],
  driverHistory: ['DriverHistoryPage.tsx'],
  driverComponents: ['components.rs'],
  widgets: ['WidgetsPage.tsx', 'ResetButton.tsx'],
  widgetInside: ['features.ts'],
  displayColor: ['controls.ts', 'DisplayColorPage.tsx', 'Presets.tsx', 'Preview.tsx', 'MonitorPicker.tsx'],
  keyboard: ['KeyboardPage.tsx', 'KeyPicker.tsx'],
  settings: ['SettingsPage.tsx', 'TransferRows.tsx'],
};

describe('places the search knows', () => {
  // The options of the widgets come from the list their pages are made of.
  it.each(PLACES.filter(({ view }) => FILES[view]))('$title is on the page $view', ({ title, view }) => {
    const files = FILES[view] ?? [];
    const text = Object.entries(sources).filter(([path]) => files.some((file) => path.endsWith(`/${file}`))).map(([, source]) => source).join('\n');
    expect([`"${title}"`, `'${title}'`, `>${title}<`].some((quoted) => text.includes(quoted))).toBe(true);
  });

  it('knows the colour picker and other tools of the widgets', () => {
    expect(PLACES).toContainEqual(expect.objectContaining({ title: 'Colour picker', view: 'widgetInside' }));
    expect(PLACES).toContainEqual(expect.objectContaining({ title: 'Do not disturb', view: 'widgetAlerts' }));
  });

  it('names each option of a page once', () => {
    const names = PLACES.map(({ title, view }) => `${view}/${title}`);
    expect(new Set(names).size).toBe(names.length);
  });
});
