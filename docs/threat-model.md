# Threat model

## Assets

- The user's files and Windows configuration.
- Integrity of the app and its update channel.
- The audit log (a record of what was changed).

## Trust boundaries

1. **UI → services.** The GPUI views run in the same Rust process, but their input is
   still treated as untrusted: service functions validate every argument, and no UI
   string becomes a raw filesystem path or command line.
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
| Privilege escalation via UI input | No scripting layer; service functions validate paths, plans and confirmations |
| Silent destructive change | Preview + tiered confirmation + audit + backups |
| Elevated sign-in task runs a file malware replaced | The task runs a copy in Program Files, writable by administrators only; paths come from Windows, not environment variables; WebView2 override variables are ignored when elevated |
| Data exfiltration | No telemetry; logs local; no network except update check |

## Non-goals

- Protecting against an attacker who already has administrator rights.
- Replacing Windows Defender or other security software.
