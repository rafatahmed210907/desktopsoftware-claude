frontend/
=========

React 19 + Vite + TypeScript + Tailwind v4 user interface rendered inside
WebView2. Built to static assets in dist/ and embedded by the Tauri app.

Commands
--------
npm install        Install dependencies.
npm run dev        Vite dev server on :5173 (used by cargo run).
npm run build      Typecheck and produce dist/.
npm run build:store
                   The same for the Microsoft Store version (docs/microsoft-store.md).
npm run test       Vitest unit tests.
npm run lint       ESLint.
npm run texts      Collect the texts for the translations (src/lang/README.txt).

Use ?mockBridge=1 in a browser to run the UI without the Rust backend.
