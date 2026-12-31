import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import { texts } from './lang/texts.mjs';
import tailwindcss from '@tailwindcss/vite';

// The Tauri dev server expects a fixed port and a clear terminal.
export default defineConfig({
  plugins: [texts(import.meta.dirname), react(), tailwindcss()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    // CHANGELOG.md lives at the repository root and is bundled into the app.
    fs: { allow: ['..'] },
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    target: 'es2022',
    sourcemap: false,
    cssCodeSplit: false,
    // The app is served from inside the exe, not over a network; the shared
    // chunk (React + motion) is ~440 kB and every page is split out lazily.
    chunkSizeWarningLimit: 500,
  },
});
