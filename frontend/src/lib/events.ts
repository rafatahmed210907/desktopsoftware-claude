import { listen, type UnlistenFn } from '@tauri-apps/api/event';

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
const useMock = typeof window !== 'undefined' && new URLSearchParams(window.location.search).has('mockBridge');

// In-page event bus standing in for Tauri events under `?mockBridge=1`.
// Kept on globalThis so hot-reloaded copies of this module share one bus.
type Handler = (payload: unknown) => void;
const busHost = globalThis as typeof globalThis & { __aioMockBus?: Map<string, Set<Handler>> };
const mockListeners = (busHost.__aioMockBus ??= new Map<string, Set<Handler>>());

/** Emits a fake backend event (mock bridge only). */
export function mockEmit(event: string, payload: unknown) {
  mockListeners.get(event)?.forEach((handler) => handler(payload));
}

/** Subscribes to a backend event. Returns a no-op unsubscriber outside Tauri. */
export async function onBackendEvent<T>(event: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  if (useMock) {
    const set = mockListeners.get(event) ?? new Set<Handler>();
    // A fresh wrapper per subscription, like Tauri's listener ids: the same
    // handler subscribed twice (StrictMode) must need two unsubscribes.
    const entry: Handler = (payload) => handler(payload as T);
    set.add(entry);
    mockListeners.set(event, set);
    if (event === SNAPSHOT_EVENT) startMockMetrics();
    return () => {
      set.delete(entry);
    };
  }
  if (!isTauri) {
    return () => {};
  }
  return listen<T>(event, (message) => handler(message.payload));
}

/** Event name for live system snapshots (matches telemetry::SNAPSHOT_EVENT). */
export const SNAPSHOT_EVENT = 'metrics://snapshot';

let mockTimer: number | undefined;

/** Plausible, gently wandering metrics so the UI can be built in a browser. */
function startMockMetrics() {
  if (mockTimer !== undefined) return;
  let t = 0;
  let totalRx = 0;
  let totalTx = 0;
  const wave = (base: number, amp: number, speed: number) => base + amp * Math.sin(t * speed) + (Math.random() - 0.5) * amp * 0.6;
  const tick = () => {
    t += 1;
    const rx = Math.max(0, wave(2.4e6, 1.8e6, 0.21));
    const tx = Math.max(0, wave(4.1e5, 3e5, 0.33));
    totalRx += rx;
    totalTx += tx;
    const usedMb = wave(10_600, 600, 0.05);
    mockEmit(SNAPSHOT_EVENT, {
      capturedAtMs: Date.now(),
      cpu: { name: 'AMD Ryzen 7 7800X3D', usagePercent: Math.min(100, Math.max(2, wave(28, 18, 0.27))), cores: 16,
        perCore: Array.from({ length: 16 }, (_, i) => Math.min(100, Math.max(0, wave(20 + (i % 5) * 9, 22, 0.2 + i * 0.03)))), temperatureC: { state: 'available', value: wave(52, 6, 0.1) }, packageWatts: { state: 'unavailable', reason: 'Mock sensor' } },
      gpu: {
        name: 'NVIDIA GeForce RTX 4070', usagePercent: { state: 'available', value: Math.max(0, wave(18, 14, 0.18)) },
        temperatureC: { state: 'available', value: wave(47, 4, 0.08) }, powerWatts: { state: 'available', value: wave(48, 20, 0.2) },
        memoryUsedMb: { state: 'available', value: 3_100 }, memoryTotalMb: { state: 'available', value: 12_282 },
      },
      memory: { usedMb: usedMb, totalMb: 32_768, usagePercent: (usedMb / 32_768) * 100, swapUsedMb: 512, swapTotalMb: 4_096 },
      network: { interfaceName: 'Ethernet', rxBytesPerSec: rx, txBytesPerSec: tx, totalRxBytes: totalRx, totalTxBytes: totalTx },
      disk: { readBytesPerSec: Math.max(0, wave(8e6, 9e6, 0.4)), writeBytesPerSec: Math.max(0, wave(3e6, 4e6, 0.31)) },
      uptimeSeconds: 86_400 + t,
      frameRate: { state: 'available', value: wave(118, 14, 0.3) },
    });
  };
  // Pre-fill a minute of history so charts aren't empty on first paint.
  for (let i = 0; i < 60; i += 1) tick();
  mockTimer = window.setInterval(tick, 1000);
}
