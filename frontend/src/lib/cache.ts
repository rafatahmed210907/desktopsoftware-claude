import { invoke } from './bridge';

interface CacheEntry {
  value: unknown;
  at: number;
}

const resolved = new Map<string, CacheEntry>();
const pending = new Map<string, Promise<unknown>>();

/** Drops cached (and in-flight) entries whose command starts with `prefix`. */
export function invalidate(prefix = '') {
  for (const key of [...resolved.keys()]) {
    if (key.startsWith(prefix)) resolved.delete(key);
  }
  for (const key of [...pending.keys()]) {
    if (key.startsWith(prefix)) pending.delete(key);
  }
}

/**
 * Caches IPC results for a short time so revisiting a page never starts from
 * zero. Concurrent callers share one in-flight request.
 */
export async function cachedInvoke<T>(
  command: string,
  args?: Record<string, unknown>,
  ttlMs = 30_000,
): Promise<T> {
  const key = `${command}:${JSON.stringify(args ?? {})}`;
  const hit = resolved.get(key);
  if (hit && Date.now() - hit.at < ttlMs) return hit.value as T;
  const inFlight = pending.get(key);
  if (inFlight) return inFlight as Promise<T>;
  const request = invoke<T>(command, args).then(
    (value) => {
      resolved.set(key, { value, at: Date.now() });
      pending.delete(key);
      return value;
    },
    (error) => {
      pending.delete(key);
      throw error;
    },
  );
  pending.set(key, request);
  return request;
}
