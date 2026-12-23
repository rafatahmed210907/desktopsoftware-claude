# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
project adheres to [Semantic Versioning](https://semver.org/).

## [1.3.4] - 2026-12-23

### Added

- With "Start with Windows" and "Always start as administrator" both on, the
  app now starts as administrator at sign-in without a prompt, so the overlay
  can show FPS right away. It is set up the next time the app runs as
  administrator, uses a protected copy in Program Files, and is removed when
  you turn either setting off or uninstall. Installed version only.

## [1.3.3] - 2026-12-23

### Added

- The overlay shows the real frame rate (FPS) of the game or app in front.
  Frames are counted from Windows' own events: nothing is injected into the
  game. Windows requires administrator rights for this, and the Overlay page
  offers a restart when they are missing.
- CPU temperature and CPU power, read from MSI Afterburner while it runs, on
  PCs that don't share them with Windows.

### Changed

- A value that shows N/A now says why on the Overlay page.

## [1.3.2] - 2026-12-21

### Fixed

- Text on Acrylic and Glass now stays readable on any wallpaper. The app
  measures your wallpaper's darkest and brightest parts and how busy it is,
  then sets a denser tint where needed. Cards stay readable even on Vivid,
  and grey secondary text is darker in light mode and brighter in dark mode.

## [1.3.1] - 2026-12-20

### Added

- Debloat: Show changes lists what was applied (with Revert), removed,
  failed, and already set on this PC.
- Services: a Stopped filter, and counts on the Running and Stopped filters.

### Changed

- Checkboxes fill with color instead of showing a tick. Debloat items that
  are already done show a box filled green (active) or purple (removed).
- Bento cards are as tall as their content, and fill the gaps around them.
- Bundled apps that are on this PC are listed first.
- The overlay settings page is laid out as cards.

### Fixed

- Turning the overlay on or opening its controls from the app froze the
  whole program: those commands created windows on the main thread.
- The CPU clock showed the base clock (3600 MHz); it now shows the live
  speed. GPU clocks are read explicitly as the current ones.
- "Always start as administrator" opened the app twice; it now restarts
  elevated before any window appears.
- Console windows flashed open (the power plan watchdog and the wallpaper
  lookup): no command the app runs shows a window any more.
- Services: columns now line up on every row, and stopped services no longer
  show a green dot.

## [1.3.0] - 2026-12-20

### Added

- Performance overlay (Utility > Monitor > Overlay): live GPU and CPU name,
  utilization, temperature, clock and power, GPU fan and video memory, RAM,
  disk and network, drawn over games and apps. Stacked, linear or double
  layout, any position on screen, background opacity, font size and color.
  Press Alt+W anywhere to open its controls, which slide in flush against
  the left edge of the screen and slide back out when closed. Record any
  shortcut you like (Windows' own, like Alt+F4, are refused).
- Debloat shows each item's real state: green when a tweak is in effect
  (even if it was set outside the app), purple when an app was removed, red
  with the reason when the last attempt failed, and greyed out for apps that
  aren't on this PC.

### Changed

- Acrylic and Glass now show your desktop wallpaper, blurred and lined up
  with the screen, under frosted cards (Glass is clearer). Windows 11's own
  acrylic is mostly grey by design, so the app draws the effect itself.

### Fixed

- Settings > About showed version 1.0.1 instead of the installed version.
- Closing an overlay window no longer hides it to the tray.

## [1.2.5] - 2026-12-20

### Added

- Glass window backdrop: frosted, see-through cards over soft color, in light
  and dark mode. It is painted by the app, so it works on every Windows build.

### Changed

- Appearance settings preview right away. Save keeps them; Revert, or leaving
  Settings without saving, puts the old look back.
- Debloat categories have divider lines between options.

### Fixed

- Device tiles with many devices (Chipset & system) squashed their rows into
  thin strips instead of scrolling; they now scroll inside the tile.
- Ring gauges cut off their glow at the ends of the arc.
- Dark mode with Acrylic looked muddy grey: Windows drew light acrylic under
  the dark theme. The window now tells Windows which theme it is in.
- Choosing the saved value again left a pending change behind.

## [1.2.4] - 2026-12-20

### Fixed

- "Check for updates" failed with "GitHub returned 403 Forbidden" once
  GitHub's limit of 60 API requests an hour for your network was used up.
  The check now falls back to github.com's release pages, which have no
  such limit; downloads are still verified against the signed checksums.
  If both fail, the message says when the limit resets.

## [1.2.3] - 2026-12-20

### Added

- Drive health like CrystalDiskInfo: the app reads SMART straight from each
  drive and shows a health percentage (NVMe: 100 minus Percentage Used; SATA
  SSD: the vendor's remaining-life attribute), plus temperature, power-on
  hours, host reads and writes, reallocated, pending and uncorrectable
  sectors. Hard disks get a status from their SMART attributes, never an
  invented percentage, and every missing reading says why.
- Power plans can be removed. Each one is exported to a backup first and can
  be restored from Removed plans; the active plan and Balanced are kept.

### Changed

- Changelog cards open and close when you click anywhere on their header.
- Game components and Driver Booster's All devices are bento grids: one tile
  per group or device category, sized to fit together without gaps.

- Debloat is now a bento grid: each category is a card with its whole list
  (Privacy, System, Appearance and AI on the first row, and so on), and app
  removal has its own section split into Microsoft extras, built-in Windows
  apps, third-party apps and PC maker apps.
- Cleaner is a bento grid too: System junk, Browsers, Graphics & crashes and
  Windows Update & logs side by side, each with its own total.

### Fixed

- Drive health showed "Unknown" for every drive: all WMI storage queries
  failed on a duplicate field, and volumes were never matched to their
  physical drive. The CPU temperature query had the same bug.
- Debloat showed raw identifiers for 92 tweaks and every app
  ("DisableTelemetry", "Microsoft.549981C3F5F10"). Every item now has a
  readable name and a description (that one is Cortana).
- Options that exclude each other, such as how many Edge tabs Alt+Tab shows,
  now let you pick only one.
- The Debloat count no longer mixes tweaks and apps into one number of 275;
  it shows 116 tweaks and 159 removable apps.

- The Utility and Driver Booster buttons in the collapsed sidebar no longer
  squash together, and the narrow rail no longer shows a scrollbar.

## [1.2.2] - 2026-12-20

### Added

- Utility Updater (`utility-updater.exe`), a small separate program that
  ships with the app. "Update now" hands the update to it: it downloads the
  new version with progress, verifies its signature and checksum, installs
  it (setup for installed copies, file replacement that keeps the data
  folder for portable ones) and reopens the app. It can also be run on its
  own from the Start menu ("Update Windows All-in-One Utility").

### Fixed

- Every build can now verify updates: the update public key is built in
  (CI can still override it), so a build without the CI secret no longer
  falls back to "open the release page".

## [1.2.1] - 2026-12-20

### Changed

- The sidebar is now a tree: each group (Monitor, Storage, Clean,
  Optimize, Activity; Driver Booster and Care) is a row with its own icon
  that expands to show its pages on a connecting line. The group with the
  current page opens by itself, and the current page has a soft filled
  highlight.

## [1.2.0] - 2026-12-20

### Added

- Driver Booster, a second mode next to Utility with its own sidebar
  (switch at the top of the sidebar; each mode remembers its last page).
- Driver scan: every device and its driver, checked against
  Microsoft-signed (WHQL) drivers from Windows Update, with Outdated,
  Missing, Problem and Up to date results, category filters and an ignore
  list.
- Driver updates through Windows Update, one at a time or all at once, with
  an optional restore point and an automatic backup of the previous driver.
- Driver history with one-click rollback to the backed-up driver.
- Driver backup and restore for all third-party drivers.
- Game components: detects and installs DirectX, Visual C++ 2005-2022,
  .NET Desktop Runtime, XNA, OpenAL, PhysX and Vulkan through winget.
- Fix tools: no sound, network failure, device errors, invalid (ghost)
  device data, bad resolution, hardware rescan and a driver report.

### Fixed

- The tray icon now shows on the Windows 11 taskbar instead of hiding in
  the overflow menu (only until you choose otherwise in Settings).
- Starting with Windows no longer hangs on the "Starting services" screen:
  startup retries, shows Try again if it still fails, and the
  "Always start as administrator" relaunch is skipped at sign-in, where its
  UAC prompt can't be answered.
- The elevated relaunch keeps its command-line arguments and waits for the
  previous copy to exit.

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

