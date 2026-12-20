// Deterministic Driver Booster mocks for browser-only UI work (`?mockBridge=1`).
import { mockEmit } from './events';
import type {
  BackupManifest,
  ComponentsReport,
  DeviceDriver,
  DisplayStatus,
  DriverCategory,
  FixReport,
  GhostDevice,
  HistoryEntry,
  ScanItem,
  ScanReport,
} from '../types/drivers';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

function device(name: string, category: DriverCategory, provider: string, version: string, date: string, problemCode = 0, problem: string | null = null, isVirtual = false, index = 0): DeviceDriver {
  return {
    deviceId: `MOCK\\${name.replace(/\W+/g, '_').toUpperCase()}\\${index}`,
    name,
    category,
    class: category,
    manufacturer: provider,
    provider,
    version,
    date,
    inf: 'oem12.inf',
    signed: true,
    signer: 'Microsoft Windows Hardware Compatibility Publisher',
    hardwareIds: [`PCI\\VEN_MOCK&DEV_${name.length}`],
    problemCode,
    problem,
    isVirtual,
  };
}

function offer(id: string, title: string, version: string, date: string, provider: string) {
  return { updateId: id, title, provider, manufacturer: provider, model: '', hardwareId: '', class: '', version, date, sizeBytes: 48_000_000, description: '' };
}

let report: ScanReport | null = null;
let ignored = new Set<string>();

/** A plausible sample PC (the browser preview can't read real hardware). */
function sampleDevices(): DeviceDriver[] {
  const cpu = Array.from({ length: 16 }, (_, index) => device('AMD Ryzen 7 7800X3D 8-Core Processor', 'processor', 'Microsoft', '10.0.26100.1', '2006-06-21', 0, null, false, index));
  return [
    ...cpu,
    device('NVIDIA GeForce RTX 4070', 'display', 'NVIDIA', '32.0.15.6094', '2026-06-11'),
    device('AMD Radeon(TM) Graphics', 'display', 'Advanced Micro Devices, Inc.', '31.0.24027.1012', '2025-04-02'),
    device('Realtek(R) Audio', 'audio', 'Realtek Semiconductor Corp.', '6.0.9549.1', '2025-08-21'),
    device('NVIDIA High Definition Audio', 'audio', 'NVIDIA', '1.4.6.3', '2026-07-23'),
    device('Realtek Gaming 2.5GbE Family Controller', 'network', 'Realtek', '10.68.815.2024', '2025-08-15'),
    device('Intel(R) Wi-Fi 6E AX210 160MHz', 'network', 'Intel', '22.250.1.2', '2025-11-02'),
    device('Samsung SSD 990 PRO 2TB', 'storage', 'Microsoft', '10.0.26100.1', '2006-06-21'),
    device('Intel(R) Wireless Bluetooth(R)', 'bluetooth', 'Intel Corporation', '23.60.0.1', '2026-07-01'),
    device('AMD GPIO Controller', 'system', 'Advanced Micro Devices, Inc', '2.2.0.130', '2025-03-04'),
    device('AMD SMBus', 'system', 'Advanced Micro Devices, Inc', '5.12.0.44', '2025-05-12'),
    device('PCI Simple Communications Controller', 'system', '', '', '', 28, 'No driver is installed for this device.'),
    device('USB Root Hub (USB 3.0)', 'usb', 'Microsoft', '10.0.26100.2', '2006-06-21'),
    device('HID Keyboard Device', 'input', 'Microsoft', '10.0.26100.1', '2006-06-21'),
    device('WAN Miniport (IP)', 'network', 'Microsoft', '10.0.26100.1', '2006-06-21', 0, null, true),
    device('WAN Miniport (IPv6)', 'network', 'Microsoft', '10.0.26100.1', '2006-06-21', 0, null, true),
    device('Microsoft Kernel Debug Network Adapter', 'network', 'Microsoft', '10.0.26100.1', '2006-06-21', 0, null, true),
  ];
}

const OFFERS: Record<string, ReturnType<typeof offer>> = {
  'NVIDIA GeForce RTX 4070': offer('u-gpu', 'NVIDIA - Display - 32.0.16.1742', '32.0.16.1742', '2026-09-30', 'NVIDIA'),
  'Realtek(R) Audio': offer('u-audio', 'Realtek Semiconductor Corp. - MEDIA - 6.0.10042.1', '6.0.10042.1', '2026-09-08', 'Realtek'),
  'Intel(R) Wi-Fi 6E AX210 160MHz': offer('u-wifi', 'Intel - Net - 23.60.1.2', '23.60.1.2', '2026-10-14', 'Intel'),
};

function buildReport(): ScanReport {
  const items: ScanItem[] = sampleDevices().map((d) => {
    const found = OFFERS[d.name];
    const status = found ? 'outdated' : d.problemCode === 28 ? 'missing' : d.problemCode ? 'problem' : 'upToDate';
    return { device: d, status, offer: found ?? null, ignored: false };
  });
  return { scannedAtMs: Date.now(), items, unmatchedOffers: [offer('u-chipset', 'Advanced Micro Devices, Inc - System - 6.10.17.152', '6.10.17.152', '2026-08-01', 'AMD')], online: true, offerError: null };
}

const history: HistoryEntry[] = [
  { id: 'h1', atMs: Date.now() - 3 * 86_400_000, kind: 'install', title: 'NVIDIA GeForce RTX 2060 SUPER', detail: 'NVIDIA - Display - 32.0.15.6094 - Installed.', ok: true, deviceId: 'x', oldVersion: '31.0.15.5222', newVersion: '32.0.15.6094', backupId: 'b1', oldInf: 'oem25.inf', newInf: 'oem31.inf', rolledBack: false },
  { id: 'h2', atMs: Date.now() - 5 * 86_400_000, kind: 'backup', title: 'Full driver backup', detail: '24 drivers backed up', ok: true, deviceId: null, oldVersion: null, newVersion: null, backupId: 'b1', oldInf: null, newInf: null, rolledBack: false },
  { id: 'h3', atMs: Date.now() - 6 * 86_400_000, kind: 'fix', title: 'Fix no sound', detail: 'Stop audio services: Done.; Start Windows Audio: Done.', ok: true, deviceId: null, oldVersion: null, newVersion: null, backupId: null, oldInf: null, newInf: null, rolledBack: false },
];

const backups: BackupManifest[] = [
  {
    id: 'b1',
    createdMs: Date.now() - 5 * 86_400_000,
    label: 'Full backup',
    drivers: [
      { deviceName: 'NVIDIA GeForce RTX 2060 SUPER', deviceId: 'x', inf: 'oem25.inf', version: '31.0.15.5222', date: '2026-03-02', provider: 'NVIDIA', folder: 'oem25' },
      { deviceName: 'Realtek(R) Audio', deviceId: 'y', inf: 'oem20.inf', version: '6.0.9549.1', date: '2025-08-21', provider: 'Realtek Semiconductor Corp.', folder: 'oem20' },
      { deviceName: 'Intel(R) Wi-Fi 6 AX201', deviceId: 'z', inf: 'oem8.inf', version: '22.250.1.2', date: '2025-11-02', provider: 'Intel', folder: 'oem8' },
    ],
    failed: [],
    sizeBytes: 1_240_000_000,
  },
];

const components: ComponentsReport = {
  wingetAvailable: true,
  components: [
    { id: 'directx', name: 'DirectX End-User Runtime', group: 'DirectX', description: 'Legacy DirectX 9-11 libraries many older games still load.', wingetId: 'Microsoft.DirectX', installed: true, version: null },
    { id: 'vc2015-x64', name: 'Visual C++ 2015-2022 (x64)', group: 'Visual C++', description: 'Runtime for most modern 64-bit games and apps.', wingetId: 'Microsoft.VCRedist.2015+.x64', installed: true, version: '14.52.37025.0' },
    { id: 'vc2015-x86', name: 'Visual C++ 2015-2022 (x86)', group: 'Visual C++', description: 'Runtime for modern 32-bit games, launchers and anti-cheat.', wingetId: 'Microsoft.VCRedist.2015+.x86', installed: true, version: '14.52.37025.0' },
    { id: 'vc2012-x64', name: 'Visual C++ 2012 (x64)', group: 'Visual C++', description: 'Needed by games built with Visual Studio 2012.', wingetId: 'Microsoft.VCRedist.2012.x64', installed: false, version: null },
    { id: 'dotnet-desktop-8', name: '.NET Desktop Runtime 8', group: '.NET', description: 'Runtime for launchers and tools built on .NET 8.', wingetId: 'Microsoft.DotNet.DesktopRuntime.8', installed: true, version: '8.0.34' },
    { id: 'xna', name: 'XNA Framework 4.0', group: 'Runtimes', description: 'Required by XNA games.', wingetId: 'Microsoft.XNARedist', installed: false, version: null },
    { id: 'openal', name: 'OpenAL', group: 'Runtimes', description: '3D audio library used by many games.', wingetId: 'CreativeTechnology.OpenAL', installed: false, version: null },
    { id: 'physx', name: 'NVIDIA PhysX', group: 'Runtimes', description: 'Physics engine runtime for PhysX games.', wingetId: 'Nvidia.PhysX', installed: true, version: '9.26.0703' },
  ],
};

const ghosts: GhostDevice[] = [
  { deviceId: 'USB\\VID_0781&PID_5581\\1', name: 'SanDisk Ultra USB Device', class: 'DiskDrive', category: 'storage' },
  { deviceId: 'USB\\VID_046D&PID_C52B\\2', name: 'Logitech USB Receiver', class: 'HIDClass', category: 'input' },
  { deviceId: 'PCI\\VEN_10DE&DEV_1F08\\3', name: 'NVIDIA GeForce RTX 2060 (previous)', class: 'Display', category: 'display' },
  { deviceId: 'ROOT\\NET\\0001', name: 'TAP-Windows Adapter V9', class: 'Net', category: 'network' },
];

const fix = (title: string, labels: string[]): FixReport => ({ title, steps: labels.map((label) => ({ label, ok: true, detail: 'Done.' })), restartRecommended: title.includes('network'), suggestUpdate: null });

function job(kind: string, title: string, percent: number | null, message: string) {
  mockEmit('job://progress', { id: `mock-${kind}`, kind, title, percent, message });
}

export async function mockDrivers(command: string, args?: Record<string, unknown>): Promise<unknown> {
  switch (command) {
    case 'drivers_last_scan':
      return report;
    case 'drivers_inventory':
      await wait(300);
      return sampleDevices();
    case 'drivers_scan': {
      const steps: [number, string][] = [
        [5, 'Reading devices and installed drivers'],
        [22, 'Found 32 devices. Checking Windows Update for newer drivers'],
        [48, 'Checking Windows Update for newer drivers'],
        [71, 'Checking Windows Update for newer drivers'],
        [90, 'Comparing drivers'],
      ];
      for (const [percent, message] of steps) {
        job('driverScan', 'Driver scan', percent, message);
        await wait(650);
      }
      report = buildReport();
      for (const item of report.items) item.ignored = item.offer !== null && ignored.has(item.offer.updateId);
      mockEmit('job://done', { id: 'mock-driverScan', kind: 'driverScan', title: 'Driver scan', ok: true, summary: '4 driver updates available.', undo: null, finishedAtMs: Date.now() });
      return report;
    }
    case 'drivers_set_ignored': {
      const { updateId, ignore } = args as { updateId: string; ignore: boolean };
      ignored = new Set(ignored);
      if (ignore) ignored.add(updateId);
      else ignored.delete(updateId);
      if (report) {
        for (const item of report.items) {
          item.ignored = item.offer !== null && ignored.has(item.offer.updateId);
          if (item.offer) item.status = item.ignored ? 'upToDate' : 'outdated';
        }
        report = { ...report };
      }
      return report;
    }
    case 'drivers_install': {
      const ids = (args as { updateIds: string[] }).updateIds;
      for (const [index, id] of ids.entries()) {
        job('driverInstall', 'Update drivers', 10 + (index / ids.length) * 85, `Installing ${id}`);
        await wait(900);
      }
      if (report) {
        for (const item of report.items) if (item.offer && ids.includes(item.offer.updateId)) Object.assign(item, { offer: null, status: 'upToDate' });
        report = { ...report, unmatchedOffers: report.unmatchedOffers.filter((o) => !ids.includes(o.updateId)) };
      }
      mockEmit('job://done', { id: 'mock-driverInstall', kind: 'driverInstall', title: 'Update drivers', ok: true, summary: `${ids.length} drivers updated.`, undo: null, finishedAtMs: Date.now() });
      return { results: ids.map((id) => ({ updateId: id, title: id, ok: true, message: 'Installed.' })), rebootRequired: false };
    }
    case 'drivers_history':
      return history;
    case 'drivers_rollback':
      return 'Rolled back to the previous driver.';
    case 'drivers_backups':
      return backups;
    case 'drivers_backup_create':
      await wait(1200);
      return backups[0];
    case 'drivers_backup_restore':
      await wait(800);
      return [{ inf: 'oem25.inf', deviceName: 'NVIDIA GeForce RTX 2060 SUPER', ok: true, message: 'Restored.' }];
    case 'drivers_backups_reveal':
      return null;
    case 'game_components':
      await wait(400);
      return components;
    case 'game_components_install': {
      const ids = (args as { ids: string[] }).ids;
      await wait(1200);
      for (const component of components.components) if (ids.includes(component.id)) component.installed = true;
      return ids.map((id) => ({ id, ok: true, message: `${id} installed.` }));
    }
    case 'drivers_fix': {
      const tool = (args as { tool: string }).tool;
      await wait(900);
      if (tool === 'sound') return fix('Fix no sound', ['Stop audio services', 'Start Audio Endpoint Builder', 'Start Windows Audio', 'Check devices']);
      if (tool === 'network') return fix('Fix network failure', ['Flush DNS cache', 'Reset Winsock', 'Reset TCP/IP', 'Check devices']);
      return fix('Scan for hardware changes', ['Scan for hardware changes']);
    }
    case 'drivers_restart_device':
      return fix('Restart device', ['Restart device']);
    case 'drivers_ghosts':
      await wait(500);
      return ghosts;
    case 'drivers_ghosts_remove':
      return fix('Clean invalid device data', (args as { deviceIds: string[] }).deviceIds.map((id) => `Remove ${id}`));
    case 'drivers_display_status':
      return { adapters: ['NVIDIA GeForce RTX 2060 SUPER (32.0.16.1742)'], basicDriver: false, problems: [] } satisfies DisplayStatus;
    case 'drivers_export_report':
      return 'C:\\mock\\driver-report.txt';
    default:
      throw new Error(`No driver mock for "${command}".`);
  }
}
