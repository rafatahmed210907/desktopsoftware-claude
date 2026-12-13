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
    case 'debloat_plan':
      return { planId: 'mock-debloat-plan', items: [], changes: [], createdAtMs: 1 } as T;
    case 'debloat_apply':
      return { planId: args?.planId, receipts: [], appliedCount: 0, failedCount: 0 } as T;
    case 'debloat_revert':
      return false as T;
    case 'quarantine_restore':
      return { id: args?.id, originalPath: '', sizeBytes: 0, quarantinedAtMs: 1 } as T;
    case 'startup_set':
    case 'quarantine_purge':
      return null as T;
    case 'updater_status':
    case 'updater_check':
    case 'updater_set_channel':
      return { phase: 'idle', detail: 'You are up to date.', available: null } as T;
    case 'updater_signing_configured':
      return false as T;
    default:
      throw new BridgeError('E_MOCK_UNKNOWN', `No mock for command "${command}".`);
  }
}

function mockSettings() {
  return {
    theme: 'midnight' as const,
    reduceMotion: false,
    glassBlur: true,
    autoHideSidebar: true,
    sidebarCollapsed: false,
    metricsIntervalMs: 1000 as const,
    networkUnit: 'bytes' as const,
    startMinimized: false,
    startWithWindows: false,
    logLevel: 'info' as const,
  };
}
