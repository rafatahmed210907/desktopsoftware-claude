import '@testing-library/jest-dom/vitest';
import { configure } from '@testing-library/react';
import { afterAll } from 'vitest';

// The usual second is too short while other builds run.
configure({ asyncUtilTimeout: 10_000 });

// The window goes with the last test of a file. A timer that a page has left
// running would then find none, and on a slow machine that fails the run.
const start = globalThis.setTimeout;
const running = new Set<ReturnType<typeof setTimeout>>();
globalThis.setTimeout = Object.assign((...args: Parameters<typeof setTimeout>) => {
  const timer = start(...args);
  running.add(timer);
  return timer;
}, start) as typeof setTimeout;
afterAll(() => {
  running.forEach((timer) => clearTimeout(timer));
  globalThis.setTimeout = start;
});
