# Updating

This is about the version from GitHub. The one from the Microsoft Store is updated by the Store and has no updater.

## How it works

1. A few seconds after launch (Updates page: *Check when the app opens*) and
   on demand, the app queries the GitHub Releases API for this repository.
2. It compares the release tag (`vMAJOR.MINOR.PATCH`) with its own version.
   A newer one is offered in a prompt with the release notes (the
   CHANGELOG.md section), **Download and install**, **Skip for now** (asked
   again next launch) and **Skip this version** (until a newer one ships).
3. The download is verified before anything runs: the Ed25519 signature over
   `SHA256SUMS` is checked with the public key embedded at build time, then
   the asset's SHA-256 is checked against it. Unsigned builds never install;
   they link to the release page instead (fail closed).
4. How it installs depends on how the copy was deployed:
   - **Installed** (an `uninstall.exe` sits next to the exe): the release's
     `*-setup.exe` runs silently with `/S /RELAUNCH`, upgrades in place,
     keeps the shortcut and Start-with-Windows choices, updates the version
     in Settings > Apps and reopens the app.
   - **Portable** (`portable.flag` next to the exe) and standalone copies:
     the new exe from the portable zip is staged next to the current one as
     `windows-all-in-one-utility.update.exe` and swapped in on the next
     start.
5. After the update, a "What's new" dialog shows that version's changelog
   once.

## Installer and portable builds

- `windows-all-in-one-utility-X.Y.Z-setup.exe`: per-user install to
  `%LOCALAPPDATA%\Programs\WindowsAllInOneUtility` (no admin). The finish page
  offers *Launch now*, *Create a desktop shortcut* and *Start with Windows*.
  The uninstaller asks before deleting settings, logs and quarantined files, see
  [utility-uninstaller.md](utility-uninstaller.md).
- `windows-all-in-one-utility-X.Y.Z-portable.zip`: unzip anywhere. The
  `portable.flag` file makes the app keep settings, quarantine, audit log and
  logs in the `data` folder beside the exe.
- `windows-all-in-one-utility-X.Y.Z-x64-from-A.B.C.update`: only for Utility Updater. It holds what has
  changed since A.B.C, see [utility-updater.md](utility-updater.md#small-updates).
- Not part of a release yet, but known to the updater: `…-setup-x86.exe` and `…-x86.zip`, `…-setup-arm64.exe` and
  `…-arm64.zip` for other processors, built by `scripts/build-arch.ps1`. They must not end in `-setup.exe` or have `portable` in their name: versions up to 1.6.1
  take the first file that does, whatever it is for.
- Built by `scripts/package-release.ps1` with NSIS (`scripts/installer.nsi`).
  `makensis` is taken from PATH or from `.tools/nsis-*` (gitignored).

## Channels

- `stable` (default) ignores prereleases.
- `beta` includes prereleases and newer stable releases.
- `off` disables checking.

## Signing keys

- `UPDATE_PUBLIC_KEY_HEX` (build-time env) embeds the 32-byte Ed25519 public
  key in the binary.
- `MINISIGN_SECRET_KEY` (CI secret) holds the matching secret: a 32-byte seed
  as 64 hex chars or base64 (a 64-byte keypair hex also works, seed first).
- The release workflow signs `dist/SHA256SUMS` with
  `cargo run -p core-update --bin sign -- dist/SHA256SUMS`, producing
  `SHA256SUMS.sig`.
- If no public key is embedded the checker still reports new versions but
  refuses to download anything. Rotating the key requires a new release
  build; older builds reject assets signed with the new key.

## Version bumps

Run `scripts/bump-version.ps1 -Version 1.0.2` - it updates the Cargo
workspace, `tauri.conf.json`, `package.json` and the lockfile root. Then add
the CHANGELOG.md entry (the in-app changelog is generated from it), rebuild
the frontend and the release exe.

## Release process

1. Bump the version and add its CHANGELOG.md section (the app bundles that
   file at build time; there is no separate in-app changelog to edit).
2. `npm --prefix frontend run build`
3. `cargo build --release --features custom-protocol`
4. Tag `vX.Y.Z` and push; the Release workflow runs the full checks, packages
   the portable zip + NSIS installer, writes and signs `SHA256SUMS`, smoke
   tests the exe and uploads everything to the GitHub release.
5. Keep a copy of the previous build in `dist\previous\` to test updates.

## Testing an update

1. Keep the current build in `dist\previous\`.
2. Publish a newer release (bump + tag).
3. Run the old exe → Updates → *Check for updates*: it should list the new
   version → *Download update* → "downloaded, restart".
4. Restart the app: the staged exe replaces the old one and the new version
   starts (check Settings → About).
