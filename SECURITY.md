# Security policy

## Supported versions

Only the latest release receives security fixes.

## Reporting a vulnerability

Please use GitHub's private **Security Advisories** ("Report a vulnerability" on the
Security tab) rather than a public issue. Include:

- Affected version and Windows build.
- Steps to reproduce.
- Impact (what an attacker or a bug could do).

We aim to acknowledge reports within a few days and will credit reporters unless
asked otherwise.

## Trust model (summary)

- The UI is native GPUI with no WebView or scripting layer; the service functions it
  calls still validate their arguments (paths, plan ids, confirmations).
- Destructive actions are allowlist-based, previewed, confirmed and audited.
- Updates are only installed after verifying a signed checksum file (minisign) and the
  SHA-256 of the downloaded asset.
- No telemetry is collected; logs remain on the device.

See [docs/threat-model.md](docs/threat-model.md) for details.
