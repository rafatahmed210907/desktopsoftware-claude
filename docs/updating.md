# Updating

## How it works (later phase)

1. The app queries the GitHub Releases API for this repository.
2. It compares the release tag (`vMAJOR.MINOR.PATCH[-pre]`) with its own version.
3. On a newer release it downloads `SHA256SUMS` and `SHA256SUMS.minisig`, verifies the
   signature with the embedded public key, then downloads the installer or portable
   zip and checks its SHA-256.

Nothing is installed unless every check passes.

## Channels

- `stable` (default) ignores prereleases.
- `beta` includes prereleases.
- `off` disables checking.

Auto-install is **off by default**; the user confirms each update.

## Signing keys

- A **minisign** key pair signs the checksum file. The public key is embedded in the
  binary; the private key lives only in CI secrets.
- An optional **code-signing certificate** signs the installer/executables to reduce
  SmartScreen warnings. Unsigned beta builds are allowed with a warning in the release
  notes.

Key rotation: generate a new key pair, add the new public key alongside the old one
for one release cycle, then remove the old key. Document the switch in the changelog.

## Portable self-update

A small helper waits for the running app to exit, renames the old executable to
`.old`, moves the new one into place, relaunches, and keeps a recovery manifest in
case something fails.

## Signing keys

Release builds can embed an Ed25519 public key via the `UPDATE_PUBLIC_KEY_HEX`
build variable. The matching 32-byte seed is stored as the `MINISIGN_SECRET_KEY`
Actions secret and used by `cargo run -p core-update --bin sign -- dist/SHA256SUMS`.
If the public key is not embedded, the update checker still reports new versions
but refuses to download or install anything. Generate a key pair once, keep the
seed offline, and pin the public key in CI. Rotating the key requires a new
release build: older builds will reject assets signed by the new key.

## Release process

Tagging `v*` (or dispatching the Release workflow) builds and verifies the Rust
workspace, packages a portable zip plus a per-user NSIS installer, writes
`SHA256SUMS`, signs it when a key secret is configured, smoke-tests the portable
executable, and uploads the assets to the GitHub release. Unsigned development
builds are allowed but display an explicit warning in the Updates screen.
