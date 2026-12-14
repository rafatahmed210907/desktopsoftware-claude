import { listen, type UnlistenFn } from '@tauri-apps/api/event';

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

/** Subscribes to a backend event. Returns a no-op unsubscriber outside Tauri. */
export async function onBackendEvent<T>(event: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  if (!isTauri) {
    return () => {};
  }
  return listen<T>(event, (message) => handler(message.payload));
}

/** Event name for live system snapshots (matches telemetry::SNAPSHOT_EVENT). */
export const SNAPSHOT_EVENT = 'metrics://snapshot';
