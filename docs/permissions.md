# Permissions

Privilege levels:

- **L0** — runs as the normal user, no elevation.
- **L1** — requires administrator; runs in an elevated helper that re-validates the request.
- **L2** — intentionally **not implemented** (dangerous or security-reducing).

| Operation | Level | Reversible | Notes |
|---|---|---|---|
| Read CPU/RAM/process metrics | L0 | n/a | `sysinfo` |
| Read network adapter counters | L0 | n/a | PDH / `GetIfTable2` |
| GPU telemetry (NVIDIA) | L0 | n/a | NVML, needs NVIDIA driver |
| Read CPU temperature (ACPI zone) | L0 | n/a | Best-effort system zone, not a CPU-package sensor; often absent on desktops |
| Read CPU temperature and power from MSI Afterburner | L0 | n/a | Reads the sensor values Afterburner shares while it runs; no driver is installed |
| Start as administrator at sign-in | L1 | n/a | Optional scheduled task with highest privileges. It runs a copy in Program Files, which standard programs can't modify; removed from Settings or by the uninstaller |
| Count a game's frames (overlay FPS) | L1 | n/a | Listens to Windows' own DirectX and graphics-kernel events (ETW), which Windows limits to administrators; never opens or injects into the game |
| Read disk predictive-failure flag | L0 | n/a | WMI `MSStorageDriver_FailurePredictStatus`; not a wear percentage |
| Read full SMART attributes | L1 | n/a | Requires admin/vendor tooling; not implemented |
| Clean user `%TEMP%` | L0 | Quarantine | Preview + confirm |
| Empty Recycle Bin | L0 | No | Typed confirmation |
| Clean `C:\Windows\Temp` | L1 | No | Elevated helper |
| Clean `C:\Windows\Prefetch` | L1 | No | Affects load times only |
| Startup apps (HKCU Run, Startup folder) | L0 | Yes | Backup folder |
| Startup apps (HKLM, scheduled tasks) | L1 | Yes | Registry export |
| Remove per-user Appx | L0 | Partial | Manifest backup |
| Remove provisioned Appx | L1 | Often reinstall | Typed confirmation |
| HKCU customization tweaks | L0 | Yes | Hive backup |
| HKLM tweaks / services | L1 | Yes | Hive backup, typed confirmation |
| Disable Defender / security policy | **L2** | — | **Never implemented** |

> This table is maintained by hand today and will be generated from operation IDs
> in a later phase so it cannot drift from the code.
