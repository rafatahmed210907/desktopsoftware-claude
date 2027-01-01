# Utility Updater

> Only in the version from GitHub. The Store updates the [Microsoft Store version](microsoft-store.md).

`utility-updater.exe` is a small separate program that ships next to the app.
It downloads the newest release, verifies it, replaces the installed version
and starts the app again. A separate program is needed because a running
Windows program cannot overwrite its own files.

## When it runs

- **From the app.** "Update now" in the update prompt (or on the Updates
  page) starts the updater with the app's process id and quits the app. The
  updater waits for the app to exit, then updates it.
- **On its own.** The Start menu shortcut *Update Windows All-in-One Utility*
  (installed copies) or double-clicking it in the portable folder checks for an
  update directly. If the app is open, it asks you to close it first.

## Flow

```
check ──► download ──► verify ──► wait for app to exit ──► apply ──► relaunch
  │           │            │                                  │
  │           │            └ Ed25519 signature on SHA256SUMS   ├ installed: setup.exe /S /RELAUNCH
  │           │              + SHA-256 of the file             └ portable: replace files, keep data\
  │           └ progress shown, size capped, written to %TEMP%
  └ GitHub Releases, stable or beta channel, compared with the app's version
```

1. **Find the app.** The updater looks for `windows-all-in-one-utility.exe`
   in its own folder. Next to it, `uninstall.exe` means an installed copy and
   `portable.flag` means a portable copy.
2. **Current version.** Passed by the app (`--current`), otherwise read from
   the app exe's version resource.
3. **Check.** Same release logic as the app (`core_update::check`): the newest
   non-draft release above the current version; beta releases only on the beta
   channel.
4. **Download.** First a small update, if the release has one from the installed
   version (see below). Otherwise installed copies get `…-setup.exe`, portable copies get
   `…-portable.zip`, with live progress. The download is capped at 200 MB and
   goes to `%TEMP%\windows-all-in-one-utility-update`.
5. **Verify (fail closed).** `SHA256SUMS.sig` must be a valid Ed25519
   signature of `SHA256SUMS` by the project key embedded in the updater at
   build time, and the file's SHA-256 must match its line in `SHA256SUMS`. If
   either check fails, or the build has no key, nothing is installed and the
   updater offers the release page instead.
6. **Wait.** Until the app's process has exited (by id when started from the
   app, otherwise until no copy from this folder is running).
7. **Apply.**
   - Installed: run the verified setup with `/S /RELAUNCH`. It is a per-user
     installer, so no administrator prompt; it replaces the files and starts
     the new version itself.
   - Portable: extract the zip over the folder, skipping `data\` so settings,
     quarantine and logs stay. The running updater renames itself to
     `utility-updater.old.exe` so its new version can be written; the old file
     is removed on the next run.
8. **Relaunch** the app (portable), show "Updated to vX.Y.Z" and close.

## Small updates

A release holds `…-<version>-x64-from-<older version>.update` for each of the last
three versions, from 1.6.4 on. It is a zip with

- `update.json`: each file of the new version with its SHA-256, and the SHA-256
  of the old file it is made from,
- `difference/`: the differences between the old and the new programs, made and
  applied by `msdelta.dll`, the part of Windows its own updates use (loaded only
  from the system folder),
- `whole/`: the other files, which are small,
- `setup.exe`: the setup without the programs. It takes them from beside it.

The file is listed in `SHA256SUMS` like every other, so it is verified in the same
way **before** anything in it is used. Then the updater checks that the installed
programs are the expected ones, builds the new ones in `%TEMP%` and compares them
with their SHA-256. Installed copies run the small setup, portable ones get the
files. If anything does not fit (a changed program, a damaged or missing file, a
Windows without `msdelta.dll`), the updater says so in its log and downloads the
whole file as before.

`scripts/package-release.ps1 -Before <folder>` makes them from the portable zips in
that folder; the release workflow fetches those of the last versions. The code is in
`crates/core-update/src/small.rs`.

## Window

A small native window (no WebView), painted with GDI in the app's dark style:
status line, progress bar, detail text, and buttons only when you need to act
(*Close the app*, *Open release page*, *Close*). It is DPI-aware and uses the
dark title bar.

## Command line

```
utility-updater.exe [--wait-pid <pid>] [--current <version>]
                    [--channel stable|beta] [--app-dir <folder>] [--no-relaunch]
```

## Packaging

- Built in CI with the same `UPDATE_PUBLIC_KEY_HEX` as the app:
  `cargo build --release -p utility-updater`.
- Installed to `%LOCALAPPDATA%\Programs\WindowsAllInOneUtility` with a Start
  menu shortcut, and placed in the portable zip next to the app.

## Older versions

Versions built without the embedded public key (the first 1.1.0 build)
cannot verify downloads, so they can only open the release page. Installing
1.2.1 or newer once by hand fixes that for good.
