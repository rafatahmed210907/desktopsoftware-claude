# Threat model

## Assets

- The user's files and Windows configuration.
- Integrity of the app and its update channel.
- The audit log (a record of what was changed).

## Trust boundaries

1. **WebView (frontend) → Rust.** The UI is untrusted for privilege purposes. It can
   only call registered IPC commands; arguments are validated in Rust. No frontend
   input becomes a raw filesystem path or command line.
2. **Rust → Windows.** Operations are allowlisted. Every destructive action is
   planned (dry-run), shown to the user, confirmed at a level matching its risk, and
   recorded in the audit log.
3. **Network → app.** The only network use is the updater (and only when enabled).

## Threats and mitigations

| Threat | Mitigation |
|---|---|
| Path traversal / junction trick deletes outside the target | Canonicalize via handle, reject reparse points, strict allowlist roots |
| Malicious update | minisign signature over `SHA256SUMS` + SHA-256 of asset; fail closed |
| Compromised release pipeline | Code-signing cert, protected release environment, review |
| Privilege escalation via WebView injection | Strict CSP, no shell/fs permissions, validated IPC |
| Silent destructive change | Preview + tiered confirmation + audit + backups |
| Data exfiltration | No telemetry; logs local; no network except update check |

## Non-goals

- Protecting against an attacker who already has administrator rights.
- Replacing Windows Defender or other security software.
