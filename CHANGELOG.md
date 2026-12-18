# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
project adheres to [Semantic Versioning](https://semver.org/).

## [1.1.0] - 2026-12-18

### Added

- "Spatial Glass" redesign: light frosted glass (with a dark mode) over a
  native Windows 11 Mica or Acrylic backdrop, liquid-glass highlights, bento
  grids, seven accent palettes and smooth spring animations throughout.
- Neon glass app icon and branding.
- Notification-area (tray) icon next to the clock: left-click opens the app,
  right-click offers Open, Close to tray and Quit. With Close to tray on
  (default), closing the window keeps the app running in the background;
  with it off, closing quits.
- Bento dashboard with a 0-100 PC health score, the top issues to fix, live
  CPU/GPU gauges, memory, storage, network, quick clean, startup impact,
  debloat status and quick settings.
- Animated, collapsible sidebar with sliding active pill, badges and a
  health mini card; browser-style Back/Forward (Alt+Left/Right, mouse
  buttons).
- Notification center with history and Undo for cleans and tweaks; Windows
  notifications when a job finishes while the app is in the background.
- Space analyzer: list and treemap views, file-type breakdown, largest
  files, and a Windows 11-style right-click menu (Open, Open in Terminal,
  Copy path, Rename, Properties, Recycle Bin, Show more options for the
  native Explorer menu).
- Large & duplicate files: byte-identical duplicate finder (size, then
  partial and full BLAKE3 hashes) with safe bulk recycling.
- 13 new cleaner categories: thumbnail cache, Chrome, Edge, Brave, Opera and
  Firefox caches, GPU shader caches, crash dumps, Windows Update downloads,
  Delivery Optimization, servicing logs, app caches and developer caches,
  with warnings when an owning app is running.
- Quarantine page to search, restore or permanently delete cleaned files.
- Debloat presets (Light, Balanced, Aggressive), Windows services and
  scheduled tasks as reversible tweaks, more privacy tweaks (Widgets,
  advertising ID, Edge startup boost, web search) and an optional System
  Restore point before applying.
- Processes page (grouped by app, CPU, memory, disk, End task, priority) and
  Services page (start, stop, start type with exact revert).
- Per-core CPU and disk read/write activity on the Performance page.
- Update prompt on launch with Download and install, Skip for now and Skip
  this version; installed copies update through the setup wizard, portable
  copies replace their own exe.
- Per-user setup wizard with Launch, desktop shortcut and Start with Windows
  options on the finish page, and a portable zip that keeps all data in its
  own folder.
- Changelog timeline built from CHANGELOG.md at build time, with collapsible
  New / Improved / Fixed / Removed cards and a "What's new" dialog after an
  update.

### Changed

- Clean, debloat, update and analysis work runs on background threads, so
  the window never freezes.
- Appearance settings: color mode, window backdrop, glass intensity, motion
  level and accent.
- Start with Windows now really registers the app at sign-in (and can start
  minimized).
- The Beta update channel also offers newer stable releases.
- Expired quarantine entries are deleted automatically after 30 days.

### Fixed

- Repeated cleaner previews no longer pile up in memory.
- Caption text contrast meets WCAG AA in light and dark mode.

### Removed

- The dark green "mythos" theme and the starfield background.

## [1.0.1] - 2026-12-15

### Added

- Global search palette (`Ctrl+K`) across pages, debloat tweaks, startup apps
  and disks, with breadcrumb locations and keyboard navigation.
- Disk health details: SMART counters (temperature, wear, power-on hours,
  read/write errors, failure prediction) on the Disks page.
- Disk space explorer: parallel recursive scanner, sortable tree, treemap,
  scan progress/cancel and delete-to-Recycle-Bin.
- Full Win11Debloat catalog (92 registry features, 12 categories) plus 159
  bundled Store apps, with multi-value plans, exact raw-value backups, whole-key
  deletion support and per-item revert.
- Startup manager with Task Manager-style controls: enable/disable via
  StartupApproved flags, delete, add and reveal entries.
- Visual effects page bound to the live Windows "Performance Options" values.
- Power plan selection with an "always keep active" watchdog and the hidden
  Ultimate Performance plan.
- "Always start as administrator" and a restart-elevated action.
- In-app changelog with release timeline cards.
- Mythos-inspired design system: green-tinted dark palette, starfield, glass
  cards, mint accent with glow, light display headings, stylized checkboxes,
  callouts and inline code chips.

### Changed

- The desktop shell is Tauri 2 + React again (the short-lived GPUI shell was
  removed); the frontend lives in `frontend/` with a Tailwind 4 design system.
- Cleaner: batch "Clean selected" now plans and executes every selected
  category instead of only previewing, and the Recycle Bin target reports the
  freed space with a direct-delete fallback.
- Cleaner: quarantine can be emptied instantly.
- Audit log details carry the cleaned target and human-readable sizes.

### Fixed

- Release builds now enable `custom-protocol`, so the shipped exe serves the
  embedded frontend instead of pointing at `localhost:5173`.
- Sidebar expand/collapse animates again (reduced-motion no longer kills all
  transitions).
- Settings switches no longer overflow their rows.
- CPU temperature falls back to thermal performance counters when the ACPI
  zone is missing.

## [0.1.0] - 2026-12-14

- Initial repository setup.

