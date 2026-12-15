# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
project adheres to [Semantic Versioning](https://semver.org/).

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

