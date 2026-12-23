# User guide

## Installing

- **Installer:** download `WindowsAllInOneUtility_x.y.z_x64-setup.exe` from the
  [Releases](https://github.com/rafatahmed210907/desktopsoftware-claude/releases) page.
  It installs for the current user (no administrator prompt needed).
- **Portable:** download the `.zip`, extract anywhere and run the `.exe`.

## First run

A short boot animation plays while the app starts its services. The dashboard then
shows live system information.

## Dashboard

- **CPU / Memory / Disk / Network** cards show live values.
- Metrics your PC or Windows cannot provide (for example CPU package wattage on stock
  Windows) are shown as **Unavailable** with the reason, never as a fake `0`.

## Sidebar

The left navigation collapses to a narrow rail and expands when you hover over it.

## Settings

- **Accent theme:** six color palettes (Midnight, Cyan, Violet, Ember, Lime, Amber).
- **Reduce motion:** disables animations.
- **Glass blur effects:** toggles translucent panels.
- **Start with Windows:** adds the app to your login startup (off by default).
- **Always start as administrator:** asks for permission when you open the app.
  Together with *Start with Windows*, the app also starts as administrator at
  sign-in, without a prompt. This is set up the next time the app runs as
  administrator, and works in the installed version (not the portable one).

## Privacy

The app collects no telemetry. Logs and settings stay on your computer.

## Cleaning and restoring files

Open **Cleaner** to preview what would be removed from your user temp folder,
Windows temp, Prefetch (admin), or the Recycle Bin. Nothing is deleted until you
confirm the preview. Cleaned files are moved into a 30-day quarantine with a
SHA-256 manifest and can be restored with one click. Files modified in the last
hour, reparse points, and anything outside the allowlisted roots are skipped.

## Startup apps

**Startup** lists programs configured to run when you sign in. Switching one off
moves it to a backup location (`RunDisabled` or a `.disabled` folder) rather than
deleting it, so switching it back on restores the original command. Entries under
HKEY_LOCAL_MACHINE are shown read-only until an elevated helper is available.

## Customization (Debloat)

**Debloat** contains only small, reversible per-user tweaks. No item is selected
by default. Review the exact registry key, value name and data before applying;
each original value is backed up first and every applied item has an **Undo**
button. Security settings, Windows Update, services and policies are not touched.
The catalog's shape is inspired by Win11Debloat (MIT) but the implementation is
native Rust and never runs PowerShell scripts.

## Audit log

**Audit log** records cleaning, quarantine, startup and customization actions:
time, operation, phase, privilege, outcome and a keyed hash of the target.
Paths are never stored in clear text and the log stays on your machine.
