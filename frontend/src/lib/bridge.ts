import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { mockEmit } from './events';

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
const useMock = typeof window !== 'undefined' && new URLSearchParams(window.location.search).has('mockBridge');

/** True in the browser preview, which can't see this PC's hardware. */
export const usingMockBridge = useMock && !isTauri;

/**
 * Made-up driver data for UI work, only with `&sampleData=1`. Without it the
 * preview shows no devices at all, so sample hardware is never mistaken for
 * the real PC.
 */
export const sampleDriverData =
  usingMockBridge && typeof window !== 'undefined' && new URLSearchParams(window.location.search).has('sampleData');

/** True only inside the real Rust shell (window APIs available). */
export const insideTauri = isTauri;

/** True when running inside the Rust shell (or the mock bridge). */
export const bridgeAvailable = isTauri || useMock;

export class BridgeError extends Error {
  constructor(
    public readonly code: string,
    message: string,
  ) {
    super(message);
    this.name = 'BridgeError';
  }
}

/**
 * Typed entry point for all backend calls. Components never touch
 * `window.chrome.webview` or Tauri internals directly.
 */
export async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (useMock) {
    return mockInvoke<T>(command, args);
  }
  if (!isTauri) {
    throw new BridgeError('E_NO_BRIDGE', 'The application bridge is unavailable outside the desktop app.');
  }
  try {
    return await tauriInvoke<T>(command, args);
  } catch (error) {
    throw new BridgeError('E_INVOKE', typeof error === 'string' ? error : String(error));
  }
}

// Deterministic mock used for browser-only UI work (`?mockBridge=1`).
// Settings persist for the page's lifetime so patches accumulate.
let mockSettingsState = mockSettings();

async function mockInvoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  switch (command) {
    case 'app_ready':
      return { version: '0.1.0-mock', platform: 'browser' } as T;
    case 'window_apply_backdrop':
      return 'none' as T;
    case 'get_settings':
      return { ...mockSettingsState } as T;
    case 'update_settings': {
      const patch = (args as { patch?: Partial<ReturnType<typeof mockSettings>> })?.patch ?? {};
      mockSettingsState = { ...mockSettingsState, ...patch };
      return { ...mockSettingsState } as T;
    }
    case 'clean_plan': {
      const sizes: Record<string, number> = {
        userTemp: 1.84e9, windowsTemp: 6.2e8, prefetch: 4.1e7, recycleBin: 9.6e8, thumbnailCache: 1.5e8,
        chromeCache: 1.1e9, edgeCache: 4.2e8, braveCache: 0, operaCache: 0, firefoxCache: 2.6e8, shaderCache: 3.1e8,
        crashDumps: 2.2e8, windowsUpdateCache: 2.4e9, deliveryOptimization: 7.7e8, windowsLogs: 1.9e8, appCaches: 6.8e8, devCaches: 3.3e9,
      };
      const target = String(args?.target ?? 'userTemp');
      return {
        planId: `mock-clean-${target}`, target,
        files: Array.from({ length: Math.min(40, Math.round((sizes[target] ?? 0) / 4e7)) }, (_, i) => ({ path: `f${i}`, sizeBytes: 1, modifiedMs: 1 })),
        skipped: [], totalBytes: sizes[target] ?? 0, createdAtMs: 1,
        runningApps: target === 'chromeCache' ? ['Google Chrome'] : [],
      } as T;
    }
    case 'clean_execute': {
      // Mirror the backend job events so toasts and Undo can be previewed.
      const id = `mock-job-${Date.now()}`;
      mockEmit('job://progress', { id, kind: 'clean', title: 'Clean User temp', percent: null, message: 'Moving 1,204 files to quarantine' });
      await new Promise((resolve) => window.setTimeout(resolve, 1400));
      mockEmit('job://done', {
        id, kind: 'clean', title: 'Clean User temp', ok: true, summary: 'Freed 1.7 GB from 1,198 items, 6 skipped (in use or protected)',
        undo: { kind: 'quarantineRestore', ids: ['q1', 'q2'] }, finishedAtMs: Date.now(),
      });
      return { planId: args?.planId, target: args?.target ?? 'userTemp', receipts: [], freedBytes: 0 } as T;
    }
    case 'known_folders':
      return [
        { id: 'home', label: 'Home', path: 'C:\\Users\\you' },
        { id: 'downloads', label: 'Downloads', path: 'C:\\Users\\you\\Downloads' },
        { id: 'desktop', label: 'Desktop', path: 'C:\\Users\\you\\Desktop' },
        { id: 'videos', label: 'Videos', path: 'C:\\Users\\you\\Videos' },
      ] as T;
    case 'analyze_folder':
      return mockAnalysis(String(args?.path ?? 'C:\\')) as T;
    case 'find_duplicates':
      return mockDuplicates(String(args?.path ?? 'C:\\Users\\you')) as T;
    case 'delete_many_to_bin':
    case 'file_rename':
      return [] as T;
    case 'file_open':
    case 'file_properties':
    case 'open_terminal_here':
    case 'shell_context_menu':
      return null as T;
    case 'process_list':
      return mockProcesses() as T;
    case 'process_kill':
      return 'mock.exe' as T;
    case 'process_set_priority':
    case 'service_control':
    case 'service_set_start_type':
      return null as T;
    case 'service_revert':
      return 'automatic' as T;
    case 'services_list':
      return mockServices() as T;
    case 'debloat_presets':
      return [
        { id: 'light', label: 'Light', description: 'Ads, tips and promoted apps only. Nothing about how Windows looks or works changes.', itemIds: ['a', 'b', 'c'] },
        { id: 'balanced', label: 'Balanced', description: 'Light plus telemetry, Copilot, Recall, AI add-ins, Widgets and web search in Start. Recommended for most PCs.', itemIds: ['a', 'b', 'c', 'd', 'e'] },
        { id: 'aggressive', label: 'Aggressive', description: 'Balanced plus background apps, Game Bar recording, error reporting and Xbox services set to manual.', itemIds: ['a', 'b', 'c', 'd', 'e', 'f'] },
      ] as T;
    case 'create_restore_point':
      return null as T;
    case 'debloat_applied':
      return ['DisableTelemetry', 'DisableCopilot'] as T;
    case 'quarantine_list':
    case 'audit_list':
      return [] as T;
    case 'debloat_list':
      return mockDebloat() as T;
    case 'startup_list':
      return [
        ['Discord', true], ['Steam Client', true], ['OneDrive', true], ['Microsoft Teams', true],
        ['Spotify', false], ['NVIDIA Broadcast', true], ['Adobe Updater', false], ['Logitech G HUB', true],
        ['Dropbox', true], ['Epic Games Launcher', true],
      ].map(([name, enabled]) => ({
        id: `hkcu-run:${String(name)}`, name, command: `"C:\\Program Files\\${String(name)}\\app.exe"`,
        location: 'currentUserRun', enabled, requiresAdmin: false,
      })) as T;
    case 'list_disks':
      return mockDisks() as T;
    case 'scan_directory': {
      const path = String((args as { path?: string })?.path ?? 'C:\\');
      return mockScan(path) as T;
    }
    case 'scan_shallow': {
      const path = String((args as { path?: string })?.path ?? 'C:\\');
      return (mockScan(path) as { entries: unknown[] }).entries as T;
    }
    case 'scan_children':
      return null as T;
    case 'scan_cancel':
    case 'delete_to_bin':
    case 'reveal_path':
      return null as T;
    case 'debloat_plan':
      return { planId: 'mock-debloat-plan', items: [], changes: [], createdAtMs: 1 } as T;
    case 'debloat_apply':
      return { planId: args?.planId, receipts: [], appliedCount: 0, failedCount: 0 } as T;
    case 'debloat_revert':
      return false as T;
    case 'quarantine_restore':
      return { id: args?.id, originalPath: '', sizeBytes: 0, quarantinedAtMs: 1 } as T;
    case 'startup_set':
    case 'startup_delete':
    case 'startup_reveal':
    case 'quarantine_purge':
    case 'power_plan_set':
    case 'power_plan_pin':
    case 'power_plan_add_ultimate':
    case 'app_restart_elevated':
      return null as T;
    case 'quarantine_purge_count':
      return 0 as T;
    case 'app_is_elevated':
      return false as T;
    case 'power_plan_pinned':
      return null as T;
    case 'power_plans_list':
      return [
        { guid: '381b4222-f694-41f0-9685-ff5bb260df2e', name: 'Balanced', active: true },
        { guid: '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c', name: 'High performance', active: false },
      ] as T;
    case 'visual_effects_get':
      return mockVisualEffects(3) as T;
    case 'visual_effects_mode':
      return mockVisualEffects(Number((args as { mode?: number })?.mode ?? 0)) as T;
    case 'visual_effect_set':
      return mockVisualEffects(3) as T;
    case 'startup_add':
      return {
        id: `hkcu-run:${String((args as { name?: string })?.name ?? 'Mock')}`,
        name: String((args as { name?: string })?.name ?? 'Mock'),
        command: String((args as { command?: string })?.command ?? ''),
        location: 'currentUserRun',
        enabled: true,
        requiresAdmin: false,
      } as T;
    case 'updater_info':
      return { currentVersion: '1.1.0', installKind: 'installed', signingConfigured: true, channel: 'stable', staged: null, updaterAvailable: true } as T;
    case 'updater_launch':
      return null as T;
    case 'updater_check':
      // ?mockBridge=1&mockUpdate=1 previews the update prompt.
      if (new URLSearchParams(window.location.search).has('mockUpdate')) {
        return {
          phase: 'idle', detail: 'Version 1.2.0 is available.',
          available: {
            version: '1.2.0', channel: 'stable', publishedAt: '2026-12-24T10:00:00Z',
            notes: '### Added\n\n- Scheduled cleaning.\n- Battery health report.\n\n### Changed\n\n- Faster duplicate finder.\n\n### Fixed\n\n- Treemap labels on high-DPI screens.\n\n### Removed\n\n- The legacy explorer view.\n',
            assetName: 'windows-all-in-one-utility-1.2.0-portable.zip', assetSize: 9.4e6, assetUrl: '',
            installer: { name: 'windows-all-in-one-utility-1.2.0-setup.exe', size: 7.9e6, url: '' },
          },
        } as T;
      }
      return { phase: 'idle', detail: "You're up to date.", available: null } as T;
    case 'updater_status':
    case 'updater_set_channel':
      return { phase: 'idle', detail: '', available: null } as T;
    case 'updater_install':
      return null as T;
    case 'updater_download':
      return { phase: 'ready', detail: 'Update 1.0.2 downloaded - restart the app to finish.', available: null } as T;
    case 'app_restart':
      return null as T;
    case 'updater_signing_configured':
      return false as T;
    default:
      if (command.startsWith('drivers_') || command.startsWith('game_components')) {
        if (!sampleDriverData) return noHardwareInPreview<T>(command);
        const { mockDrivers } = await import('./driverMocks');
        return (await mockDrivers(command, args)) as T;
      }
      throw new BridgeError('E_MOCK_UNKNOWN', `No mock for command "${command}".`);
  }
}

function mockDisks() {
  const health = { status: 'good' as const };
  return [
    {
      id: 'C:\\', name: 'Mock NVMe SSD', mount: 'C:\\', kind: 'ssd' as const, fileSystem: 'NTFS',
      totalBytes: 512 * 1024 ** 3, freeBytes: 180 * 1024 ** 3, usedBytes: 332 * 1024 ** 3, health,
      smart: { temperatureC: 41, wearPercent: 12, powerOnHours: 1240, readErrors: 0, writeErrors: 0, predictFailure: false },
    },
    {
      id: 'D:\\', name: 'Mock HDD', mount: 'D:\\', kind: 'hdd' as const, fileSystem: 'NTFS',
      totalBytes: 2 * 1024 ** 4, freeBytes: 900 * 1024 ** 3, usedBytes: 1124 * 1024 ** 3,
      health: { status: 'unknown' as const, reason: 'Mock drive exposes no SMART status' },
      smart: { temperatureC: null, wearPercent: null, powerOnHours: null, readErrors: null, writeErrors: null, predictFailure: null },
    },
  ];
}

function mockScan(path: string) {
  const entries = [
    { name: 'Users', isDir: true, sizeBytes: 71 * 1024 ** 3, files: 508869, folders: 75618 },
    { name: 'Windows', isDir: true, sizeBytes: 24 * 1024 ** 3, files: 210000, folders: 32000 },
    { name: 'Program Files', isDir: true, sizeBytes: 12.5 * 1024 ** 3, files: 96_000, folders: 8_400 },
    { name: 'pagefile.sys', isDir: false, sizeBytes: 8 * 1024 ** 3, files: 1, folders: 0 },
    { name: 'hiberfil.sys', isDir: false, sizeBytes: 6.4 * 1024 ** 3, files: 1, folders: 0 },
    { name: 'Temp', isDir: true, sizeBytes: 2.6 * 1024 ** 3, files: 5194, folders: 1402 },
  ].map((entry) => ({
    ...entry,
    path: `${path.replace(/\\$/, '')}\\${entry.name}`,
    modifiedMs: Date.now() - 86_400_000,
  }));
  return {
    root: path,
    entries,
    totalSize: entries.reduce((sum, entry) => sum + entry.sizeBytes, 0),
    totalFiles: entries.reduce((sum, entry) => sum + entry.files, 0),
    totalFolders: entries.reduce((sum, entry) => sum + entry.folders, 0),
    skipped: 0,
    elapsedMs: 42,
  };
}

function mockVisualEffects(mode: number) {
  const effects = [
    ['animate-windows', 'Animate windows when minimizing and maximizing'],
    ['animate-controls', 'Animate controls and elements inside windows'],
    ['fade-menus', 'Fade or slide menus into view'],
    ['slide-combo', 'Slide open combo boxes'],
    ['smooth-scroll', 'Smooth-scroll list boxes'],
    ['fade-tooltips', 'Fade or slide ToolTips into view'],
    ['drag-full-windows', 'Show window contents while dragging'],
    ['font-smoothing', 'Smooth edges of screen fonts'],
    ['thumbnails', 'Show thumbnails instead of icons'],
    ['icon-label-shadows', 'Use drop shadows for icon labels on the desktop'],
    ['peek', 'Enable Peek'],
    ['taskbar-animations', 'Animations in the taskbar'],
    ['transparency', 'Transparency effects'],
  ];
  return {
    mode,
    effects: effects.map(([id, label]) => ({
      id,
      label,
      description: 'Mock effect used in browser previews.',
      enabled: mode === 1 ? true : mode === 2 ? false : true,
    })),
  };
}

function mockSettings() {  return {
    theme: 'midnight' as const,
    mode: 'light' as const,
    glassIntensity: 'normal' as const,
    motionLevel: 'full' as const,
    backdrop: 'mica' as const,
    desktopNotifications: true,
    closeToTray: true,
    updateChannel: 'stable' as const,
    autoCheckUpdates: true,
    skippedVersion: '',
    autoHideSidebar: true,
    sidebarCollapsed: false,
    metricsIntervalMs: 1000 as const,
    networkUnit: 'bytes' as const,
    startMinimized: false,
    startWithWindows: false,
    alwaysStartAsAdmin: false,
    logLevel: 'info' as const,
  };
}

function mockAnalysis(root: string) {
  const GB = 1024 ** 3;
  const categories = [
    ['video', 84 * GB, 412], ['programs', 41 * GB, 39_200], ['images', 22 * GB, 61_400], ['diskImages', 18 * GB, 6],
    ['code', 15 * GB, 402_000], ['archives', 9.4 * GB, 820], ['documents', 6.1 * GB, 12_300], ['audio', 3.2 * GB, 2_100],
    ['system', 2.2 * GB, 51_000], ['other', 12 * GB, 98_000],
  ] as const;
  const files = [
    ['Win11_24H2_x64.iso', 'diskImages', 6.1], ['Ubuntu-24.04.vhdx', 'diskImages', 11.8], ['Wedding 4K master.mov', 'video', 9.4],
    ['GoPro_Trip_2026.mp4', 'video', 7.2], ['Steam\\steamapps\\pak01.vpk', 'programs', 4.4], ['Backup-2025.zip', 'archives', 3.9],
    ['RAW\\IMG_0412.CR3', 'images', 0.09], ['node_modules.7z', 'archives', 2.1], ['Lecture recording.mkv', 'video', 2.6],
    ['Photoshop project.psd', 'images', 1.3],
  ] as const;
  return {
    root, totalBytes: categories.reduce((s, c) => s + c[1], 0), totalFiles: categories.reduce((s, c) => s + c[2], 0), totalFolders: 75_618,
    categories: categories.map(([category, bytes, files]) => ({ category, bytes, files })),
    largest: files
      .map(([name, category, gb]) => ({ path: `${root.replace(/\\$/, '')}\\Users\\you\\${name}`, name: name.split('\\').pop(), sizeBytes: gb * GB, modifiedMs: Date.now() - gb * 86_400_000 * 9, category }))
      .sort((a, b) => b.sizeBytes - a.sizeBytes),
    skipped: 12, elapsedMs: 3_410,
  };
}

function mockDuplicates(root: string) {
  const MB = 1024 ** 2;
  const group = (name: string, size: number, places: string[]) => ({
    hash: `${name}-${size}`, sizeBytes: size * MB, wastedBytes: size * MB * (places.length - 1),
    files: places.map((place, i) => ({ path: `${root}\\${place}\\${name}`, modifiedMs: Date.now() - (places.length - i) * 86_400_000 * 30 })),
  });
  const groups = [
    group('Installer-Setup.exe', 812, ['Downloads', 'Downloads\\old', 'Desktop']),
    group('Holiday video.mp4', 640, ['Videos', 'Downloads']),
    group('Thesis final (2).pdf', 24, ['Documents', 'Documents\\Backup', 'Desktop']),
    group('IMG_2041.JPG', 6, ['Pictures', 'Pictures\\Phone import']),
  ];
  return { root, groups, filesScanned: 184_220, bytesHashed: 4.2 * 1024 ** 3, wastedBytes: groups.reduce((s, g) => s + g.wastedBytes, 0), elapsedMs: 6_200 };
}

function mockProcesses() {
  const apps: [string, number, number, number][] = [
    ['chrome.exe', 14, 2.1e9, 9e5], ['Code.exe', 6, 1.2e9, 2e5], ['Discord.exe', 5, 6.1e8, 0], ['explorer.exe', 1, 2.4e8, 1e4],
    ['svchost.exe', 48, 9.2e8, 4e5], ['steam.exe', 3, 3.3e8, 0], ['dwm.exe', 1, 1.6e8, 0], ['Spotify.exe', 4, 4.4e8, 5e4],
    ['MsMpEng.exe', 1, 2.9e8, 3e6], ['csrss.exe', 2, 6e6, 0], ['lsass.exe', 1, 2.1e7, 0], ['Teams.exe', 6, 9.8e8, 1e5],
  ];
  let pid = 1000;
  return apps.flatMap(([name, count, memory, disk]) =>
    Array.from({ length: count }, (_, i) => ({
      pid: (pid += 4), parentPid: 4, name, exe: `C:\\Program Files\\${name.replace('.exe', '')}\\${name}`,
      cpuPercent: Math.random() * (name === 'chrome.exe' ? 3 : 1.2), memoryBytes: memory / count * (1 + (i % 3) * 0.2),
      diskReadPerSec: disk / count, diskWritePerSec: disk / count / 3, startTime: 0,
      critical: ['svchost.exe', 'dwm.exe', 'csrss.exe', 'lsass.exe'].includes(name),
    })),
  );
}

function mockServices() {
  const rows: [string, string, string, string, string, boolean][] = [
    ['DiagTrack', 'Connected User Experiences and Telemetry', 'Enables data collection and sharing with Microsoft.', 'running', 'automatic', false],
    ['RpcSs', 'Remote Procedure Call (RPC)', 'The RPCSS service is the Service Control Manager for COM and DCOM servers.', 'running', 'automatic', true],
    ['Spooler', 'Print Spooler', 'Spools print jobs and handles interaction with the printer.', 'running', 'automatic', false],
    ['XblGameSave', 'Xbox Live Game Save', 'Syncs save data for Xbox Live save-enabled games.', 'stopped', 'manual', false],
    ['WSearch', 'Windows Search', 'Provides content indexing, property caching and search results.', 'running', 'delayed', false],
    ['Fax', 'Fax', 'Enables you to send and receive faxes.', 'stopped', 'manual', false],
    ['WinDefend', 'Microsoft Defender Antivirus Service', 'Helps protect users from malware and other potentially unwanted software.', 'running', 'automatic', true],
    ['MapsBroker', 'Downloaded Maps Manager', 'Windows service for application access to downloaded maps.', 'stopped', 'disabled', false],
  ];
  return {
    services: rows.map(([name, displayName, description, state, startType, prot]) => ({ name, displayName, description, state, startType, pid: state === 'running' ? 1200 : null, canStop: true, protected: prot })),
    changed: { MapsBroker: 'delayed' },
  };
}

function mockDebloat() {
  const item = (id: string, category: string, name: string, description: string, extra: Record<string, unknown> = {}) => ({
    id, category, name, description, recommendation: 'review', privilege: 'standard', kind: 'registry', target: '', windows11Only: false, ...extra,
  });
  return [
    item('DisableTelemetry', 'Privacy & Suggested Content', 'DisableTelemetry', 'Stops diagnostic data, tailored experiences and activity history uploads.', { privilege: 'elevated' }),
    item('DisableBing', 'Privacy & Suggested Content', 'DisableSuggestions', 'Removes tips, suggestions and ads in Start, Settings and the lock screen.', { privilege: 'elevated' }),
    item('x-adid', 'Privacy & Suggested Content', 'Disable advertising ID', 'Stops apps from using your advertising ID for personalized ads.', { recommendation: 'safe' }),
    item('x-typing', 'Privacy & Suggested Content', 'Disable typing insights', 'Stops Windows collecting typing statistics for suggestions.', { recommendation: 'safe' }),
    item('DisableCopilot', 'AI', 'DisableCopilot', 'Turns off Windows Copilot for this user.'),
    item('x-recall', 'AI', 'DisableRecall', 'Turns off Recall snapshots.', { privilege: 'elevated' }),
    item('x-edgeai', 'AI', 'DisableEdgeAI', 'Removes Copilot from the Edge sidebar.'),
    item('svc-diagtrack', 'Services', 'Disable telemetry service (DiagTrack)', 'Connected User Experiences and Telemetry. Takes effect after restart.', { privilege: 'elevated' }),
    item('svc-fax', 'Services', 'Disable Fax service', 'Unused on almost every PC.', { privilege: 'elevated', recommendation: 'safe' }),
    item('task-ceip', 'Scheduled tasks', 'Disable Customer Experience Improvement tasks', 'CEIP consolidator and USB data collection tasks.', { privilege: 'elevated', kind: 'scheduledTask', recommendation: 'safe' }),
    item('appx-clipchamp', 'Bundled apps', 'Clipchamp', 'Removes the bundled Store app for this user.', { kind: 'appx', recommendation: 'safe' }),
    item('appx-news', 'Bundled apps', 'Microsoft News', 'Removes the bundled Store app for this user.', { kind: 'appx', recommendation: 'safe' }),
  ];
}

/** Driver Booster in the browser preview: no hardware, no fake devices. */
function noHardwareInPreview<T>(command: string): T {
  switch (command) {
    case 'drivers_last_scan':
      return null as T;
    case 'drivers_inventory':
    case 'drivers_history':
    case 'drivers_backups':
    case 'drivers_ghosts':
      return [] as T;
    case 'game_components':
      return { wingetAvailable: false, components: [] } as T;
    default:
      throw new BridgeError('E_PREVIEW', "The browser preview can't see this PC's hardware. Open the desktop app to do this.");
  }
}
