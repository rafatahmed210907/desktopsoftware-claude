// The preview shows the real version instead of a made-up one.
import { version as appVersion } from '../../package.json';
import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { mockEmit } from './events';
import { mockKeyboard } from './keyboardMocks';
import { language, told } from '../lang/say';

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

/** Commands whose answers have texts to read, and where in them. Names of files and programs stay as they are. */
const WITH_TEXTS = /^(debloat_(list|presets|plan|status|applied|apply|revert)|visual_effects_get|drivers_(fix|history|backups|scan|last_scan|install|display_status|backup_restore|rollback)|repair_system|drive_check|game_components(_install)?|programs_(check|last|update)|updater_\w+|memory_integrity|transfer_open|widgets_status|clean_execute)$/;
const TEXT_FIELDS = /^(name|title|label|description|hint|detail|details|message|error|reason|summary|note|warning|problem|risk)$/;

function translated<T>(command: string, answer: T): T {
  if (language() === 'en' || !WITH_TEXTS.test(command)) return answer;
  const walk = (value: unknown, field: string): unknown => {
    if (typeof value === 'string') {
      // “Light” is also the name of a colour mode.
      if (command === 'debloat_presets' && field === 'label' && value === 'Light') return told('Light (preset)');
      return TEXT_FIELDS.test(field) ? told(value) : value;
    }
    if (Array.isArray(value)) return value.map((item) => walk(item, field));
    if (value === null || typeof value !== 'object') return value;
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, walk(item, key)]));
  };
  return walk(answer, '') as T;
}

let answersDue = 0;

/** Whether a backend call has not answered yet (a scan, an installation, ...). */
export function callsAreRunning(): boolean {
  return answersDue > 0;
}

/**
 * Typed entry point for all backend calls. Components never touch
 * `window.chrome.webview` or Tauri internals directly.
 */
export async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (useMock) {
    return translated(command, await mockInvoke<T>(command, args));
  }
  if (!isTauri) {
    throw new BridgeError('E_NO_BRIDGE', 'The application bridge is unavailable outside the desktop app.');
  }
  answersDue += 1;
  try {
    return translated(command, await tauriInvoke<T>(command, args));
  } catch (error) {
    throw new BridgeError('E_INVOKE', typeof error === 'string' ? error : String(error));
  } finally {
    answersDue -= 1;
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
    case 'window_let_go':
      return false as T;
    case 'metrics_recent':
      return [] as T;
    case 'get_settings':
      return { ...mockSettingsState } as T;
    case 'update_settings': {
      const patch = (args as { patch?: Partial<ReturnType<typeof mockSettings>> })?.patch ?? {};
      mockSettingsState = { ...mockSettingsState, ...patch };
      return { ...mockSettingsState } as T;
    }
    case 'clean_measure':
      return ((args?.targets as string[] | undefined) ?? []).map((_, i) => ({ bytes: 1.84e9 / (i + 1), files: 40 })) as T;
    case 'scan_forget':
      return null as T;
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
      return [] as T;
    case 'file_rename': {
      const path = String(args?.path ?? '');
      return `${path.slice(0, path.lastIndexOf('\\') + 1)}${String(args?.newName ?? '')}` as T;
    }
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
    case 'overlay_get':
    case 'overlay_set':
      return ((args as { settings?: unknown })?.settings ?? { enabled: false, metrics: ['gpuName', 'gpuUtil', 'gpuTemp', 'gpuPower', 'cpuUtil', 'cpuTemp', 'ramPercent'], layout: 'stacked', x: 100, y: 3, opacity: 35, fontSize: 'standard', fontColor: 'white', hotkey: 'Alt+W', monitors: [], followMouse: false, hideIdle: false }) as T;
    case 'keyboard_get':
    case 'keyboard_set':
    case 'keyboard_watch':
    case 'keyboard_labels':
    case 'keyboard_preview':
    case 'keyboard_state':
    case 'keyboard_voice':
    case 'keyboard_monitors':
      return mockKeyboard(command, args) as T;
    case 'overlay_hotkeys':
      return ['Alt+W', 'Alt+Shift+W', 'Ctrl+Shift+O', 'Alt+F10'] as T;
    case 'overlay_frame_rights':
    case 'overlay_set_frame_rights':
      return { state: args?.on === true ? 'afterSignIn' : 'off', command: 'Add-LocalGroupMember -SID S-1-5-32-559 -Member S-1-5-21-1-2-3-1001' } as T;
    case 'overlay_panel_toggle':
    case 'overlay_panel_close':
    case 'overlay_capture':
      return null as T;
    case 'debloat_status':
      return { active: ['w11-disabletelemetry', 'w11-enabledarkmode', 'svc-fax'], revertible: ['w11-disabletelemetry'], removed: ['appx-clipchamp.clipchamp'], notInstalled: ['appx-ad2f1837.myhp', 'appx-dellinc.dellsupportassistforpcs'], failed: [{ id: 'w11-disablerecall', detail: 'Access is denied. Run as administrator.' }] } as T;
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
    case 'quarantine_restore_many':
      return { restored: args?.ids ?? [], failed: [] } as T;
    case 'startup_set':
    case 'startup_delete':
    case 'startup_restore':
    case 'startup_reveal':
    case 'quarantine_purge':
    case 'power_plan_set':
    case 'power_plan_pin':
    case 'power_plan_add_ultimate':
    case 'power_plan_remove':
    case 'power_plan_restore':
    case 'app_restart_elevated':
      return null as T;
    case 'quarantine_purge_count':
      return 0 as T;
    case 'repair_system':
      await new Promise((done) => setTimeout(done, 800));
      return [
        { label: 'Windows component store', outcome: 'fine', detail: 'Nothing is damaged.' },
        { label: 'System files', outcome: 'repaired', detail: 'Damaged files were found and replaced.' },
      ] as T;
    case 'drive_check':
      return { label: 'Drive C:', outcome: 'fine', detail: 'No errors were found.' } as T;
    case 'drive_optimize':
    case 'drive_repair_later':
    case 'memory_test_open':
    case 'windows_security_open':
    case 'firewall_restore':
    case 'wake_task_set':
    case 'transfer_save':
    case 'transfer_open':
    case 'firewall_backup':
      return null as T;
    case 'memory_integrity':
      return true as T;
    case 'hibernation_get':
    case 'hibernation_set':
    case 'hibernation_menu':
      return { supported: true, on: true, fileBytes: 6.8 * 1024 ** 3, fastStartup: true, inMenu: false } as T;
    case 'wake_tasks':
      return [
        { path: '\\Backup\\Nightly backup', name: 'Nightly backup', wakes: true, enabled: true },
        { path: '\\Microsoft\\Windows\\Media Center\\Recording', name: 'Recording', wakes: false, enabled: true },
      ] as T;
    case 'battery_health':
      return [{ name: 'SMP DELL 1VX1H93', design: 56000, full: 47230, cycles: 212 }] as T;
    case 'battery_report':
      return 'battery-report.html' as T;
    case 'app_is_elevated':
      return false as T;
    case 'power_plan_pinned':
      return null as T;
    case 'power_plans_removed':
      return [{ guid: 'a1841308-3541-4fab-bc81-f71556f20b4a', name: 'Power saver', removedAtMs: Date.now() - 3_600_000 }] as T;
    case 'power_plans_list':
      return [
        { guid: '381b4222-f694-41f0-9685-ff5bb260df2e', name: 'Balanced', active: true },
        { guid: '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c', name: 'High performance', active: false },
        { guid: '89a8f91e-99f5-4b9d-b618-3cf8bc0d900d', name: 'Ultimate Performance', active: false },
        { guid: 'bcefa6da-1e5a-4518-a4c2-7a32d92f870e', name: 'Ultimate Performance', active: false },
      ] as T;
    case 'visual_effects_get':
      return mockVisualEffects(3) as T;
    case 'visual_effects_mode':
      return { ...mockVisualEffects(Number((args as { mode?: number })?.mode ?? 0)), restorable: true } as T;
    case 'visual_effects_restore':
      return mockVisualEffects(3) as T;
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
      return { currentVersion: appVersion, installKind: 'installed', signingConfigured: true, channel: 'stable', staged: null, updaterAvailable: true } as T;
    case 'updater_launch':
    case 'uninstaller_open':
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
      if (command.startsWith('display_color_')) {
        const { mockDisplayColor } = await import('./displayColorMocks');
        return (await mockDisplayColor(command, args)) as T;
      }
      if (command.startsWith('widgets_') || command === 'window_wallpaper') {
        const { mockWallpaper, mockWidgets } = await import('./widgetMocks');
        return (await (command === 'window_wallpaper' ? mockWallpaper() : mockWidgets(command, args))) as T;
      }
      if (command.startsWith('drivers_') || command.startsWith('game_components') || command.startsWith('programs_')) {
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
      smart: { temperatureC: 41, wearPercent: 12, powerOnHours: 1240, readErrors: null, writeErrors: null, predictFailure: null, healthPercent: 88, uncorrectableErrors: 0, dataReadBytes: 41e12, dataWrittenBytes: 23e12, source: 'NVMe health log', unavailableReason: null },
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
    language: new URLSearchParams(window.location.search).get('language') ?? 'en',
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
  // Real catalog names for every category (see core-debloat/data/labels.json).
  return [
    item('w11-disabletelemetry', 'Privacy & Suggested Content', 'Turn off telemetry and ad tracking', 'Stops diagnostic data, the advertising ID, tailored experiences and online speech recognition.', { privilege: 'elevated' }),
    item('w11-disablesuggestions', 'Privacy & Suggested Content', 'Turn off tips and suggested apps', 'Removes suggested apps, tips and promotions from Start, Settings and File Explorer.', { privilege: 'elevated' }),
    item('w11-disablelocationservices', 'Privacy & Suggested Content', 'Turn off location services', 'Blocks Windows and apps from using this PC\'s location.', { privilege: 'elevated' }),
    item('w11-disableedgeads', 'Privacy & Suggested Content', 'Turn off ads in Edge', 'Stops Microsoft Edge showing sponsored content, shopping offers and suggestions.', { privilege: 'elevated' }),
    item('w11-revertcontextmenu', 'System', 'Restore the classic right-click menu', 'Brings back the full menu without "Show more options".'),
    item('w11-disablefaststartup', 'System', 'Turn off Fast startup', 'Shut down fully every time. Fixes some dual-boot and driver problems; startup is a little slower.', { privilege: 'elevated' }),
    item('w11-disablemouseacceleration', 'System', 'Turn off mouse acceleration', 'Turns off "Enhance pointer precision" so the pointer moves exactly as far as your hand.'),
    item('w11-enabledarkmode', 'Appearance', 'Use dark mode', 'Switches Windows and apps to the dark theme.'),
    item('w11-disabletransparency', 'Appearance', 'Turn off transparency effects', 'Makes the taskbar, Start and windows solid. Can help on slower PCs.'),
    item('w11-disablecopilot', 'AI', 'Turn off Copilot', 'Removes Copilot from the taskbar and turns it off through policy.', { privilege: 'elevated' }),
    item('w11-disablerecall', 'AI', 'Turn off Recall', 'Stops Windows saving snapshots of your screen (Copilot+ PCs).', { privilege: 'elevated' }),
    item('w11-disableedgeai', 'AI', 'Turn off AI in Edge', 'Turns off Copilot and other AI features in Microsoft Edge.', { privilege: 'elevated' }),
    item('w11-disabledvr', 'Gaming', 'Turn off background game recording', 'Stops Game DVR from recording gameplay in the background. Can improve game performance.', { privilege: 'elevated' }),
    item('w11-disablegamebarintegration', 'Gaming', 'Turn off Xbox Game Bar', 'Stops Game Bar from opening and removes its pop-up when a controller connects.', { privilege: 'elevated' }),
    item('w11-disablestartrecommended', 'Start Menu & Search', 'Hide Recommended in Start', 'Removes the recommended files and apps section from the Start menu.'),
    item('w11-disablebing', 'Start Menu & Search', 'Turn off Bing in Windows Search', 'Windows Search shows results from this PC only, with no web results.', { privilege: 'elevated' }),
    item('w11-startallappsgrid', 'Start Menu & Search', 'Start All apps: grid', 'Shows the All apps list in Start as a grid of icons.', { choice: 'startallapps' }),
    item('w11-startallappslist', 'Start Menu & Search', 'Start All apps: list', 'Shows the All apps list in Start as an alphabetical list.', { choice: 'startallapps' }),
    item('w11-disablesettingshome', 'Other', 'Hide the Settings home page', 'Settings opens on System instead of the Home page with account and promo cards.', { privilege: 'elevated' }),
    item('w11-disablebravebloat', 'Other', 'Turn off Brave extras', 'Turns off Brave Rewards, Wallet, VPN and Leo AI in the Brave browser.', { privilege: 'elevated' }),
    item('w11-disablesnapassist', 'Multi-tasking', 'Turn off Snap Assist', 'Windows stops suggesting other windows to fill the space after you snap one.'),
    item('w11-hidetabsinalttab', 'Multi-tasking', 'Alt+Tab: show windows only', 'Alt+Tab no longer lists Edge tabs.', { choice: 'alttab' }),
    item('w11-show3tabsinalttab', 'Multi-tasking', 'Alt+Tab: show 3 recent Edge tabs', 'Alt+Tab lists your 3 most recent Edge tabs next to windows.', { choice: 'alttab' }),
    item('w11-show5tabsinalttab', 'Multi-tasking', 'Alt+Tab: show 5 recent Edge tabs', 'Alt+Tab lists your 5 most recent Edge tabs next to windows.', { choice: 'alttab' }),
    item('w11-taskbaralignleft', 'Taskbar', 'Align the taskbar to the left', 'Moves Start and taskbar icons to the left, like Windows 10.'),
    item('w11-hidesearchtb', 'Taskbar', 'Taskbar search: hidden', 'Removes search from the taskbar. Press Windows+S to search.', { choice: 'tbsearch' }),
    item('w11-showsearchicontb', 'Taskbar', 'Taskbar search: icon only', 'Shows search as a small icon on the taskbar.', { choice: 'tbsearch' }),
    item('w11-enableendtask', 'Taskbar', 'Add End task to the taskbar menu', 'Right-click an app on the taskbar to close it when it freezes.'),
    item('w11-hidetaskview', 'Taskbar', 'Hide the Task View button', 'Removes the Task View button from the taskbar.'),
    item('w11-showknownfileext', 'File Explorer', 'Show file extensions', 'Shows .exe, .pdf and other extensions so you can tell file types apart.'),
    item('w11-showhiddenfolders', 'File Explorer', 'Show hidden files and folders', 'File Explorer shows files and folders that are normally hidden.'),
    item('w11-explorertothispc', 'File Explorer', 'File Explorer opens to This PC', 'New File Explorer windows start on This PC with your drives.', { choice: 'explorerstart' }),
    item('w11-explorertohome', 'File Explorer', 'File Explorer opens to Home', 'New File Explorer windows start on Home.', { choice: 'explorerstart' }),
    item('w11-hidegallery', 'File Explorer', 'Hide Gallery in File Explorer', 'Removes Gallery from the File Explorer sidebar.', { privilege: 'elevated' }),
    item('w11-preventupdateautoreboot', 'Windows Update', 'No automatic restart after updates', 'Windows waits for you to restart instead of rebooting while you\'re signed in.', { privilege: 'elevated' }),
    item('w11-disabledeliveryoptimization', 'Windows Update', 'Stop sharing updates with other PCs', 'Delivery Optimization stops uploading updates to other PCs.', { privilege: 'elevated' }),
    item('svc-diagtrack', 'Services', 'Disable telemetry service (DiagTrack)', 'Connected User Experiences and Telemetry. Takes effect after restart.', { privilege: 'elevated' }),
    item('svc-fax', 'Services', 'Disable Fax service', 'Unused on almost every PC.', { privilege: 'elevated', recommendation: 'safe' }),
    item('task-ceip', 'Scheduled tasks', 'Disable Customer Experience Improvement tasks', 'CEIP consolidator and USB data collection tasks.', { privilege: 'elevated', kind: 'scheduledTask', recommendation: 'safe' }),
    item('task-feedback', 'Scheduled tasks', 'Disable feedback prompts tasks', 'Stops Windows asking for feedback.', { privilege: 'elevated', kind: 'scheduledTask', recommendation: 'safe' }),
    item('appx-clipchamp.clipchamp', 'Microsoft extras', 'Clipchamp', 'Video editor', { kind: 'appx', recommendation: 'safe', target: 'Clipchamp.Clipchamp' }),
    item('appx-microsoft.549981c3f5f10', 'Microsoft extras', 'Cortana', 'Microsoft\'s retired voice assistant', { kind: 'appx', recommendation: 'safe', target: 'Microsoft.549981C3F5F10' }),
    item('appx-microsoft.bingnews', 'Microsoft extras', 'Microsoft News', 'Headlines from MSN', { kind: 'appx', recommendation: 'safe', target: 'Microsoft.BingNews' }),
    item('appx-microsoft.microsoftsolitairecollection', 'Microsoft extras', 'Solitaire Collection', 'Card games with ads', { kind: 'appx', recommendation: 'safe', target: 'Microsoft.MicrosoftSolitaireCollection' }),
    item('appx-microsoft.windowscalculator', 'Built-in Windows apps', 'Calculator', 'Standard, scientific and unit calculator', { kind: 'appx', recommendation: 'review', target: 'Microsoft.WindowsCalculator' }),
    item('appx-microsoft.windowsstore', 'Built-in Windows apps', 'Microsoft Store', 'Needed to reinstall Store apps', { kind: 'appx', recommendation: 'review', target: 'Microsoft.WindowsStore' }),
    item('appx-microsoft.xboxgamingoverlay', 'Built-in Windows apps', 'Xbox Game Bar', 'Game overlay, capture and chat', { kind: 'appx', recommendation: 'review', target: 'Microsoft.XboxGamingOverlay' }),
    item('appx-king.com.candycrushsaga', 'Third-party apps', 'Candy Crush Saga', 'Puzzle game', { kind: 'appx', recommendation: 'safe', target: 'king.com.CandyCrushSaga' }),
    item('appx-spotifyab.spotifymusic', 'Third-party apps', 'Spotify', 'Music streaming', { kind: 'appx', recommendation: 'safe', target: 'SpotifyAB.SpotifyMusic' }),
    item('appx-4df9e0f8.netflix', 'Third-party apps', 'Netflix', 'Streaming video', { kind: 'appx', recommendation: 'safe', target: '4DF9E0F8.Netflix' }),
    item('appx-ad2f1837.myhp', 'PC maker apps', 'myHP', 'HP device hub', { kind: 'appx', recommendation: 'review', target: 'AD2F1837.myHP' }),
    item('appx-dellinc.dellsupportassistforpcs', 'PC maker apps', 'Dell SupportAssist', 'Dell support and updates', { kind: 'appx', recommendation: 'review', target: 'DellInc.DellSupportAssistforPCs' }),
  ];
}

/** Driver Updater in the browser preview: no hardware, no fake devices. */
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
