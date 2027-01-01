# Driver Updater: architecture

> Only in the version from GitHub. The [Microsoft Store version](microsoft-store.md) has no Driver Updater.

Driver Updater is the second mode of the app, next to Utility. It finds
outdated, missing and broken drivers, installs updates, keeps game
runtimes current and repairs common hardware problems. It follows the
same rules as the rest of the app: nothing is changed without a preview,
every change is backed up first, every privileged action is audited, and
anything that needs administrator rights says so and fails safely.

## Where drivers come from

The project has no driver database of its own: a copy would be out of date the
next day. A scan asks these sources, all at once, and says which of them answered:

| Source | What it knows | What the app does |
| --- | --- | --- |
| Windows Update (WUA) | Drivers Microsoft offers this PC | Installs them |
| Microsoft Update Catalog (`catalog.rs`) | Every signed driver makers have handed to Microsoft, also those Windows Update doesn't offer | Installs them |
| NVIDIA (`makers.rs`) | The newest Game Ready driver for each card | Shows it, opens NVIDIA's page |
| AMD (`makers.rs`) | Adrenalin and the chipset software | Shows it, opens AMD's page |
| Intel (`makers.rs`) | Graphics, Wi-Fi, Bluetooth, network and more, by hardware ID | Shows it, opens Intel's page |

### The Microsoft Update Catalog

The catalog has no programming interface, so its pages are read. For each chip
from a maker (`VEN_10EC&DEV_8125`), not each device, the newest packages for this
Windows are looked at. A driver is only offered when

- its own page lists a hardware ID of the device and this PC's architecture,
- it was made for this release of Windows or an older one, and
- it is newer than the installed driver by date **and** by version.

The download comes from Microsoft's servers over HTTPS, is checked against the
SHA-256 on the page, unpacked with `expand.exe` and installed with
`pnputil /add-driver /install`, which refuses packages without a valid signature.
When Windows keeps the driver in use because it fits better, the app says so.

### The makers

The maker's drivers are large setups, so the app never downloads or runs them.
Radeon cards before the RX 5000 series have packages of their own and are not
compared with the current one.

### Windows Update

Through the Windows Update Agent (WUA) COM API, the same service Windows Settings
> Optional updates > Driver updates uses:

- Every package is WHQL-signed by Microsoft and published by the hardware
  vendor (Intel, AMD, NVIDIA, Realtek, ...) for specific hardware IDs.
- WUA matches packages to the PC's devices itself, so a driver is only
  offered for hardware it was published for.
- Download and install go through Windows' own installer, which validates
  signatures and creates the device driver package in the driver store.

## Program updates

`programs.rs` reads what is installed from the registry and compares it with the
index of winget's community repository, more than 17,000 programs. The index
(`source2.msix`, about 4 MB) is downloaded from Microsoft at most every four hours
and kept in the app's folder; the comparison happens on the PC, and what is
installed is never sent anywhere. A program is found by its installer code first,
otherwise by its name, and then the publisher has to be the same. Updates run
`winget upgrade --id <id> --exact`, one after the other.

`gear.rs` knows makers of mice, keyboards, headsets and controllers by their USB
numbers. The newest version comes from the maker's own update service (ATK,
GameSir), from winget's index, or from nowhere: then the page says that the maker
publishes no version and links to its downloads. Numbers of chips that many brands
share, Redragon among them, are not assigned to any of them.

## Layers

```
frontend/src/components/drivers/*        React pages (Driver Updater mode)
        │ invoke / job://progress
crates/app/src/ipc/drivers.rs            Tauri commands, jobs, audit, state
        │
crates/core-drivers                      domain crate (no Tauri)
  ├─ inventory.rs   devices + installed drivers (WMI: Win32_PnPEntity,
  │                 Win32_PnPSignedDriver), problem codes, categories
  ├─ catalog.rs     Microsoft Update Catalog: search, download, install
  ├─ makers.rs      newest drivers of NVIDIA, AMD and Intel
  ├─ programs.rs    installed programs against winget's index, updates
  ├─ gear.rs        software of mice, keyboards and controllers
  ├─ wua.rs         Windows Update driver search / download / install (COM)
  ├─ scan.rs        merges inventory + WUA offers into a ScanReport:
  │                 Outdated / Missing / Problem / UpToDate per device
  ├─ backup.rs      pnputil export of driver packages, restore, rollback
  ├─ components.rs  game runtimes catalog: detect (registry/files),
  │                 install through winget
  ├─ fixes.rs       hot-fix tools (sound, network, device errors,
  │                 ghost devices, resolution) built on pnputil, netsh, SCM
  ├─ history.rs     JSONL log of every driver operation
  └─ ignore.rs      ignored driver offers (by update id)
```

## Scan

1. **Inventory** (about 1 to 3 s): `Win32_PnPSignedDriver` gives every
   device's driver version, date, provider, INF and signer;
   `Win32_PnPEntity` adds the Configuration Manager error code. Devices are
   grouped into categories (Display, Audio, Network, Bluetooth, Storage,
   Chipset/System, USB, Input, Printers, Cameras, Other).
2. **Offers** (30 s to 2 min, network): WUA search
   `IsInstalled=0 and Type='Driver' and IsHidden=0`. Each result is an
   `IWindowsDriverUpdate` with hardware ID, provider, model, class and
   date.
3. **Match**: offers are joined to devices by hardware ID. A device with an
   offer is **Outdated**; a device with error 28 (no driver) is
   **Missing**; any other error code is a **Problem**; the rest are
   **Up to date**. Ignored offers are listed separately.

Scanning is read-only and works without administrator rights.

## Update

Per driver or "Update all", always as a background job:

1. Optional System Restore point (on by default, setting).
2. **Backup**: the device's current driver package (`oemNN.inf`) is
   exported with `pnputil /export-driver` into
   `C:\ProgramData\Windows All-in-One Utility\driver-backups\<backup-id>\`, with a
   `manifest.json`. Only administrators can change that folder; backups of versions before
   1.6.5 are brought over the first time. It stays when the app is removed.
3. WUA download, then install. Requires elevation; without it the job
   fails before step 2 with a readable message.
4. A history entry records device, old and new version, backup id and
   whether a restart is required. The audit log records the change.

**Rollback** (from History): re-installs the backed-up package with
`pnputil /add-driver <inf> /install`, then removes the newer package with
`pnputil /delete-driver <oem> /uninstall` when it is still present.

## Backup & restore

- Back up all third-party drivers (`pnputil /export-driver * <dir>`) or a
  selection. Each backup has a manifest listing device, version, date,
  provider and INF.
- Restore a whole backup or single drivers with
  `pnputil /add-driver <dir>\*.inf /subdirs /install`.
- Backups are never deleted automatically.

## Game components

A catalog (`data/components.json`) of runtimes games depend on: DirectX
End-User Runtime, Visual C++ Redistributables (2005 to 2022, x86 and x64),
.NET Desktop Runtime, XNA Framework 4.0, OpenAL, PhysX, Vulkan Runtime.
Each entry has a detection rule (uninstall registry display name and/or a
file such as `System32\d3dx9_43.dll`) and a winget package id. Installing
runs `winget install --id <id> --exact --silent` as a job.

## Hot-fix tools

| Tool | What it does | Admin |
| --- | --- | --- |
| Fix no sound | Restarts Windows Audio and Audio Endpoint Builder, restarts audio devices with errors, then searches for audio driver updates. | yes |
| Fix network failure | Flushes DNS, resets Winsock and the TCP/IP stack, restarts network adapters with errors. If you tick them, also the proxy of Windows and the firewall rules, which are exported first and can be brought back. A restart may be needed. | yes |
| Repair Windows | DISM checks and repairs the store of system files, then SFC the files themselves, with progress and a plain result (`core-system/src/repair.rs`). | yes |
| Fix device errors | Lists devices with Configuration Manager error codes and their meaning; restarts a device or rescans hardware. | yes |
| Clean invalid device data | Lists disconnected ("ghost") devices from `pnputil /enum-devices /disconnected` and removes the selected ones. They come back if the hardware is plugged in again. | yes |
| Fix bad resolution | Detects the Microsoft Basic Display Adapter (no GPU driver) and offers the display driver update. | no |
| System information | Hardware and driver summary, exportable to a text file. | no |

Every tool previews what it will do and asks for confirmation.

## Data on disk

```
<data>/drivers/history.jsonl        one line per operation
<data>/drivers/ignored.json         ignored update ids
<data>/drivers/last-scan.json       last ScanReport (instant reopen)
<data>/drivers/programs.db          winget's index
<data>/drivers/last-programs.json   last check of the programs
C:\ProgramData\Windows All-in-One Utility\
  driver-backups\<id>\              exported packages + manifest.json
  firewall-backups\                 rules from before a reset
```

## UI

The sidebar has a mode switch at the top: **Utility** and **Driver
Updater**. Switching cross-fades the sidebar's navigation and opens the
mode's home page; each mode remembers its last page.

Driver Updater pages:

- **Scan**: a large ring with Scan / Stop, live stage text and progress,
  then the results: summary counters, category filter, and grouped lists
  (Outdated, Missing, Problems, Up to date) with Update / Update all,
  Ignore, details and vendor links.
- **Program updates**: programs with a newer version, and the software of mice,
  keyboards and controllers.
- **Game components**: installed / missing runtimes with Install.
- **Backup & restore**: create backups, browse and restore them.
- **Tools**: hot-fix tool cards and System information.
- **History**: every install, backup, restore and rollback, with Roll back.

## Safety summary

- Read-only until the user confirms an action.
- Microsoft-signed packages only, installed by Windows itself. Setups of the makers
  are never run by the app.
- Backup before every update; rollback from History.
- Optional restore point before updates. It is needed for an offer of Windows that fits no known device: there is no driver to
  back up then. If one of the drivers can't be saved, nothing is installed.
- Elevation required for installs and fixes, checked up front.
- Every change audited.
