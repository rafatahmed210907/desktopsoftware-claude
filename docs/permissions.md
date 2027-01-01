# Permissions

Privilege levels:

- **L0** — runs as the normal user, no elevation.
- **L1** — requires administrator; works only while the app itself runs as administrator, and says so otherwise.
- **L2** — intentionally **not implemented** (dangerous or security-reducing).

| Operation | Level | Reversible | Notes |
|---|---|---|---|
| Read CPU/RAM/process metrics | L0 | n/a | `sysinfo` |
| Read network adapter counters | L0 | n/a | PDH / `GetIfTable2` |
| GPU telemetry (NVIDIA) | L0 | n/a | NVML, needs NVIDIA driver |
| Read CPU temperature (ACPI zone) | L0 | n/a | Best-effort system zone, not a CPU-package sensor; often absent on desktops |
| Read CPU temperature and power from MSI Afterburner | L0 | n/a | Reads the sensor values Afterburner shares while it runs; no driver is installed |
| Read CPU temperature from Core Temp or HWiNFO | L0 | n/a | The same way, from what they share for other programs |
| Start as administrator at sign-in | L1 | n/a | Optional scheduled task with highest privileges. It runs a copy in Program Files, which standard programs can't modify; removed from Settings or by the uninstaller |
| Count a game's frames (overlay FPS) | L1 | n/a | Listens to Windows' own DirectX and graphics-kernel events (ETW), which Windows limits to administrators and the group *Performance Log Users*; never opens or injects into the game |
| Put your account into the group *Performance Log Users* | L1 | Yes | Only when you ask for it on the Overlay page, so that FPS works without administrator rights. Every program of the account can then listen to such events. Taken back on the same page or by the uninstaller; the Store edition shows the command instead |
| Show pressed keys and mouse buttons (keyboard overlay) | L0 | n/a | Raw Input, no hooks, nothing injected; off by default; only the shown keys leave the input thread and nothing is stored. See [keyboard-overlay.md](keyboard-overlay.md) |
| Read disk predictive-failure flag | L0 | n/a | WMI `MSStorageDriver_FailurePredictStatus`; not a wear percentage |
| Read full SMART attributes | L1 | n/a | Requires admin/vendor tooling; not implemented |
| Start, stop and configure the widgets | L0 | Yes | A separate program that never runs elevated, also when the app does. See [widgets.md](widgets.md) |
| Control the music of a paired phone (widgets) | L0 | n/a | Bluetooth RFCOMM to the Barcontrol app, only while Phone music is on the bar. See [phone-music.md](phone-music.md) |
| Hand shortcuts to the widgets over programs that run as administrator | L1 | n/a | A second process of the app (`--widget-keys`), only while the app runs as administrator and the widgets have key options on. It has a keyboard hook only while such a program is in front, and in full screen hands over Alt+Tab alone. Alt+Tab, the Windows key and what is pressed with it, and the volume keys go to the widgets, never what is typed. Nothing is logged or stored. See [widgets.md](widgets.md#safety) |
| Clean user `%TEMP%` | L0 | Quarantine | Preview + confirm |
| Empty Recycle Bin | L0 | No | Typed confirmation |
| Clean `C:\Windows\Temp` | L1 | No | Only while the app runs as administrator |
| Clean `C:\Windows\Prefetch` | L1 | No | Affects load times only |
| Startup apps (HKCU Run, Startup folder) | L0 | Yes | Backup folder |
| Startup apps (HKLM, scheduled tasks) | L1 | Yes | Registry export |
| Remove per-user Appx | L0 | Partial | Manifest backup |
| Remove provisioned Appx | L1 | Often reinstall | Typed confirmation |
| HKCU customization tweaks | L0 | Yes | Hive backup |
| HKLM tweaks / services | L1 | Yes | Hive backup, typed confirmation |
| Repair Windows (DISM, SFC) | L1 | No | The tools of Windows, with fixed arguments; Windows may load files from Windows Update |
| Check a drive (CHKDSK) | L1 | No | Reads only while you work; a repair waits for the next restart and only after you confirm it |
| Optimize a drive (TRIM, defragmentation) | L1 | n/a | Whichever Windows has for the kind of drive |
| Reset the proxy and the firewall rules (Fix network failure) | L1 | Firewall: yes | Only if you tick it; the rules are exported to a file first |
| Hibernation, tasks that wake the PC | L1 | Yes | `powercfg` and the Task Scheduler |
| Battery health | L0 | n/a | The battery report of Windows, read and deleted |
| Move settings to another PC | L0/L1 | Yes | One file you save yourself; a preview first, and each tweak goes through the same backup as in Debloat |
| Disable Defender / security policy | **L2** | — | **Never implemented** |

> This table is maintained by hand today and will be generated from operation IDs
> in a later phase so it cannot drift from the code.
