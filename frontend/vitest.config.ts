import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';
import { texts } from './lang/texts.mjs';

export default defineConfig({
  plugins: [texts(import.meta.dirname), react()],
  // The in-app changelog imports the repository's CHANGELOG.md (../).
  server: { fs: { allow: ['..'] } },
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: ['./src/test/setup.ts'],
    include: ['src/**/*.test.{ts,tsx}'],
    // Pages with a hundred keys or options take their time on a busy machine.
    testTimeout: 30_000,
  },
});
