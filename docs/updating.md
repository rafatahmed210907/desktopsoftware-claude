# Updating

## How it works

1. The app queries the GitHub Releases API for this repository (Updates page →
   *Check for updates*).
2. It compares the release tag (`vMAJOR.MINOR.PATCH`) with its own version.
3. On a newer release it downloads the portable `.zip` asset together with the
   release's `SHA256SUMS` and `SHA256SUMS.sig`.
4. The Ed25519 signature over `SHA256SUMS` is verified with the public key
   embedded at build time, then the archive's SHA-256 is checked against it.
5. Only after both checks pass is the executable extracted and staged next to
   the current one as `windows-all-in-one-utility.update.exe`.
6. The UI shows **"Update downloaded - restart the app to finish"**. On the
   next launch the old binary is swapped for the staged one and the app
   restarts into the new version.

Nothing is installed unless every check passes, and unsigned releases are
rejected (fail closed).

## Channels

- `stable` (default) ignores prereleases.
- `beta` includes prereleases.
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
the CHANGELOG entry (and the in-app `frontend/src/data/changelog.ts`), rebuild
the frontend and the release exe.

## Release process

1. Bump the version and update the changelogs.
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
