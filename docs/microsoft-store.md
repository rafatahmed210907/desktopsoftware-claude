# The edition for the Microsoft Store

The same app, built with another switch and packed as MSIX. In the Store since 1 January 2027 as
**[Desktop Utility & Widgets](https://apps.microsoft.com/detail/9MVF1NKBSZ8Z)**, free. **Debloat and Driver Updater are not in it.**
The Store signs the package, so nobody needs a certificate for it.

## Build it

```powershell
./scripts/build-msix.ps1
```

makes `dist/store/desktop-utility-widgets-<version>-<architecture>.msix`. It needs the Windows SDK (`makeappx`, `makepri`).
`UTILITY_EDITION=store` is what makes the difference in Rust (`core_model::STORE`) and in the widgets
(`smooth_platform::package::STORE`), and `npm run build:store` in the pages (`frontend/src/lib/edition.ts`).
Without them, everything is as always.

The three names in `crates/app/msix/identity.json` come from Partner Center, *Product identity*. Without them the package
can only be looked at.

## What is different

| | Normal | Store |
|---|---|---|
| Name | Windows All-in-One Utility | Desktop Utility & Widgets: a name may not begin with one of Microsoft's |
| Icon | `crates/app/icons` | `crates/app/icons-store`, without the four panes |
| Administrator rights | some tools need them | never. Debloat, Startup, Services, Visual effects, Driver Updater and five categories of the cleaner are not in it, nor are repairing Windows, checking and optimizing drives, hibernation and the tasks that wake the PC |
| Moving settings to another PC | tweaks, widgets, power plan | widgets and power plan |
| Updates | Utility Updater, from GitHub | from the Store; no updater, no pages for updates and the changelog |
| Program updates | yes | no: the Store does not want programs of others offered |
| Start with Windows | an entry in the registry | the startup tasks in `AppxManifest.xml`, both off at first |
| Shortcut on the desktop | the setup asks | `desktop7:Shortcut` in `AppxManifest.xml`: Windows 11 makes it with the installation and removes it with the app, Windows 10 ignores it. It starts the file and not the app, which may then have no package; `package::start_as_app` starts the app instead |
| Widgets at the first start | are turned on and say so | ask first |
| Opening other programs | directly | through Explorer, see below |

## Why so much is different

What a package writes to `HKEY_CURRENT_USER` or creates in `AppData` goes to a private copy that only the package sees, and
that is deleted with it. So:

- pages that change settings of Windows in the registry would do nothing, and are left out;
- a program that is started from a package would write into that copy as well. Start and the bar start everything, so
  Explorer is asked to do it (`crates/core-system/src/package.rs`, `vendor/smooth/crates/platform/src/package.rs`).

Do not have this edition and the normal one installed at the same time: both want the taskbar.
