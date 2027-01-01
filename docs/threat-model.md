# Threat model

## Assets

- The user's files and Windows configuration.
- Integrity of the app and its update channel.
- The audit log (a record of what was changed).

## Trust boundaries

1. **Renderer → services.** The interface runs in a WebView2 renderer and is treated
   as untrusted: it is granted no filesystem, shell or network capability, so the only
   way out is a Tauri command, and the commands validate every argument. No string
   from the interface becomes a raw filesystem path or command line.
2. **Rust → Windows.** Operations are allowlisted. Every destructive action is
   planned (dry-run), shown to the user, confirmed at a level matching its risk, and
   recorded in the audit log.
3. **Network → app.** The updater (when enabled), Driver Updater and what is set up in
   the widgets. Answers are data: versions, names and links. Links only open on the
   maker's own domain, and nothing downloaded is run except Windows packages that pass
   the checksum and the signature check.
4. **Phone → widgets.** What a paired phone says over Bluetooth, once Phone music is on the bar. It is data to be
   shown, limited in size, in a program that never runs elevated.

## Threats and mitigations

| Threat | Mitigation |
|---|---|
| Path traversal / junction trick deletes outside the target | Canonicalize via handle, reject reparse points, strict allowlist roots |
| Malicious update | minisign signature over `SHA256SUMS` + SHA-256 of asset; fail closed |
| Compromised release pipeline | Code-signing cert, protected release environment, review |
| Privilege escalation via UI input | The renderer gets no filesystem or shell capability; commands validate paths, plans and confirmations |
| A tampered or injected script in the renderer | Content security policy pinned to `'self'`, devtools off, and the frontend embedded in the exe rather than loaded from disk |
| Silent destructive change | Preview + tiered confirmation + audit + backups |
| Elevated sign-in task runs a file malware replaced | The task runs a copy in Program Files, writable by administrators only; paths come from Windows, not environment variables; WebView2 override variables are ignored when elevated |
| The widgets' program file is replaced by malware and started by the elevated app | It is created as a child of Explorer, so it gets ordinary rights, and is closed if it is elevated anyway |
| A tampered copy of the widgets arrives with an update | They are inside the setup and the zip, which are covered by the signed `SHA256SUMS` |
| A manipulated driver from the Microsoft Update Catalog | HTTPS from Microsoft's hosts only, SHA-256 from the catalog, and `pnputil` refuses packages without a valid signature |
| A crafted program id reaches the winget command line | Ids are checked letter by letter and passed as separate arguments |
| A paired phone sends the widgets something crafted | Only paired devices are asked, and only while Phone music is on the bar. Lengths, lists and texts are limited, covers count only if asked for, and no message can make the PC do anything. See [phone-music.md](phone-music.md#safety-and-privacy) |
| Data exfiltration | No telemetry; logs local; a driver scan sends chip numbers to Microsoft, never what is installed; no other network use except the update check, Windows Update, version lists and what the user sets up in the widgets (weather, calendars, GitHub activity) |

## Non-goals

- Protecting against an attacker who already has administrator rights.
- Replacing Windows Defender or other security software.
