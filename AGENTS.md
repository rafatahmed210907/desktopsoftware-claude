# Agent instructions

Windows All-in-One Utility: a Tauri 2 + React desktop app for Windows
maintenance, monitoring and debloating, written in Rust with a TypeScript
frontend.

## Commands

- Frontend: `cd frontend && npm install`, `npm run dev`, `npm run build`,
  `npm run typecheck`, `npm run lint`, `npm run test`
- Rust: `cargo check --workspace`, `cargo clippy --workspace --all-targets`,
  `cargo test --workspace`, `cargo fmt --all`
- Release: build the frontend first, then
  `cargo build --release --features custom-protocol` (the feature embeds the
  frontend; without it the window loads `localhost:5173`).
- Version bump: `./scripts/bump-version.ps1 -Version X.Y.Z`, then add the
  CHANGELOG.md section (the in-app changelog is generated from it).
- Package: build the app and `cargo build --release -p utility-updater`, then
  `./scripts/package-release.ps1 -Version X.Y.Z` builds the portable zip and
  the per-user NSIS installer (`scripts/installer.nsi`), both with the updater.

## Layout

- `crates/app` - Tauri shell, IPC commands, settings, audit, telemetry.
- `crates/core-*` - domain crates: metrics providers, cleaner/quarantine,
  debloat catalog + engine, startup/power/visual-effects services, storage,
  updater, the disk scanner and space analyzer (`core-files`), and
  processes + Windows services (`core-process`), and Driver Booster
  (`core-drivers`: device inventory, Windows Update driver offers,
  pnputil backup/rollback, game components, hot fixes; see
  `docs/driver-booster.md`).
- `crates/updater` - Utility Updater (`utility-updater.exe`): downloads,
  verifies and installs releases, then relaunches the app; native GDI window.
  See `docs/utility-updater.md`.
- `frontend/` - React 19 + Vite + Tailwind 4 UI. Views live under
  `frontend/src/components/<feature>/`.

## Design system

"Spatial Glass": light frosted glass by default (dark glass as the second
mode) over a native Mica/Acrylic window backdrop, laid out in bento grids.

- Use the tokens in `frontend/src/styles/tokens.css` (`bg`, `surface`,
  `surface-2`, `border`, `text`, `muted`, `faint`, `accent`, `good`, `warn`,
  `bad`, plus radii, blur, elevation and motion tokens). Never hardcode
  colors in components. Appearance is keyed off `<html>` data attributes:
  `data-mode` (light/dark), `data-theme` (accent), `data-glass` (intensity),
  `data-motion`, `data-backdrop` (native/mesh); see `lib/appearance.ts`.
- Build UI from the primitives in `frontend/src/components/ui/` (`GlassCard`,
  `BentoGrid`, `Button`, `IconButton`, `SegmentedControl`, `Switch`,
  `ContextMenu`, `Popover`, `Dialog`, `ConfirmDialog`, `Tooltip`,
  `RingGauge`, `ProgressBar`, `Sparkline`, `VirtualList`, ...).
- Surfaces: `panel glass` for cards, `glass-raised` for menus/dialogs,
  `glass-pill` for tracks. `liquid` (SVG refraction) only on a few hero
  surfaces: it costs GPU time.
- Motion comes from `motion/react` using the presets in `lib/motion.ts`;
  animate only transform/opacity/filter. Every animation must respect the
  Motion setting (Full/Reduced/Off) and the OS reduce-motion preference.
- The accent theme must control every accent-derived visual (glow, charts,
  buttons, selection).
- Primary actions use `--accent` with `--on-accent` text; destructive actions
  use `--bad` (`Button variant="danger"`) and always confirm first.
- The window is frameless (`decorations: false`, `transparent: true`); the
  custom `TitleBar` owns dragging and the caption buttons.

## Safety rules

- Never delete user data permanently: cleaner files go to quarantine, disk
  explorer deletions go to the Recycle Bin.
- Registry changes are backed up (exact raw values) before writing and must be
  revertible.
- Anything requiring elevation is marked and fails with a readable error.
- Every privileged action is written to the audit log.

## Verification before finishing

`cargo fmt --check`, `cargo clippy --workspace --all-targets`, `cargo test
--workspace`, and frontend `typecheck`, `lint`, `test`, `build`.
