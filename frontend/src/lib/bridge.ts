import { invoke as tauriInvoke } from '@tauri-apps/api/core';

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
const useMock = typeof window !== 'undefined' && new URLSearchParams(window.location.search).has('mockBridge');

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
async function mockInvoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  switch (command) {
    case 'app_ready':
      return { version: '0.1.0-mock', platform: 'browser' } as T;
    case 'get_settings':
      return mockSettings() as T;
    case 'update_settings': {
      const patch = (args as { patch?: Partial<ReturnType<typeof mockSettings>> })?.patch ?? {};
      return { ...mockSettings(), ...patch } as T;
    }
    case 'clean_plan':
      return {
        planId: 'mock-clean-plan', target: args?.target ?? 'userTemp',
        files: [], skipped: [], totalBytes: 0, createdAtMs: 1,
      } as T;
    case 'clean_execute':
      return { planId: args?.planId, target: args?.target ?? 'userTemp', receipts: [], freedBytes: 0 } as T;
    case 'quarantine_list':
    case 'audit_list':
    case 'startup_list':
    case 'debloat_list':
      return [] as T;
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
    case 'updater_status':
    case 'updater_check':
    case 'updater_set_channel':
      return { phase: 'idle', detail: 'You are up to date.', available: null } as T;
    case 'updater_download':
      return { phase: 'ready', detail: 'Update 1.0.2 downloaded - restart the app to finish.', available: null } as T;
    case 'app_restart':
      return null as T;
    case 'updater_signing_configured':
      return false as T;
    default:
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
    reduceMotion: false,
    glassBlur: true,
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
