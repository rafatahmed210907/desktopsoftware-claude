# Security policy

## Supported versions

Only the latest release receives security fixes. The version in the
[Microsoft Store](https://apps.microsoft.com/detail/9MVF1NKBSZ8Z) gets them with its next update, which can take a little longer.

## Reporting a vulnerability

Please use GitHub's private **Security Advisories** ("Report a vulnerability" on the
Security tab) rather than a public issue. Include:

- Affected version and Windows build.
- Steps to reproduce.
- Impact (what an attacker or a bug could do).

We aim to acknowledge reports within a few days and will credit reporters unless
asked otherwise.

## Trust model (summary)

- The UI is a local page in WebView2 (Tauri). It loads nothing from the internet, and the
  commands it calls validate their arguments (paths, plan ids, confirmations).
- Destructive actions are allowlist-based, previewed, confirmed and audited.
- Updates are only installed after verifying a signed checksum file (minisign) and the
  SHA-256 of the downloaded asset. The version from the Microsoft Store is updated by the Store.
- No telemetry is collected; logs remain on the device.

See [docs/threat-model.md](docs/threat-model.md) for details.
