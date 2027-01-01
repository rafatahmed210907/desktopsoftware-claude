# False alarms of antivirus programs

The files of a release are flagged by a few scanners. This page says why that happens, what the
programs do that a scanner looks at twice, and how to report it.

Want a version that is tested and signed by Microsoft? [Desktop Utility & Widgets](https://apps.microsoft.com/detail/9MVF1NKBSZ8Z)
is this app in the Microsoft Store, without Debloat and Driver Updater. What is different: [microsoft-store.md](microsoft-store.md).

## Why

- **Nothing on GitHub is signed yet.** Without a certificate every new file starts as something nobody knows. See
  [code-signing.md](code-signing.md).
- **Guesses of machine learning.** `Trojan:Win32/Wacatac.B!ml` and `Suspicious.low.ml.score` are not names of a known
  virus. The model compares traits of the file with those of others.

## What the programs do, and why

| What a scanner sees | What it is for |
|---|---|
| A hook for the keyboard, and keys that are sent | The shortcuts of the widgets (Win, Alt + Tab, Win + V) and the keyboard overlay. Nothing typed is kept |
| The clipboard is watched | The clipboard list, which can be switched off |
| Programs are ended, services stopped, tasks changed | Task manager, services, startup apps and Debloat, each on a click |
| Files are moved in large numbers | The cleaner: it puts them in quarantine for 30 days first |
| A window that takes the place of the taskbar | The bar of the widgets |
| A setup is downloaded and started | Updates, checked against a signature of ours (Ed25519) and SHA-256 |
| Drivers are installed | Driver Updater, from Windows Update and the makers |
| Two programs start each other | The second one brings the taskbar of Windows back if the widgets should fail |

There is no code that hides, encrypts or packs anything, writes into other programs, reads
passwords or cookies, or sends data anywhere. What goes to the internet is in [PRIVACY.md](../PRIVACY.md).

## Reporting it, for each release

Send the public file from the release page, with the name of the detection, the link to the source and the table above.

| Scanner | Where |
|---|---|
| Microsoft | <https://www.microsoft.com/en-us/wdsi/filesubmission>, signed in, as *Software developer* |
| Bkav | `fpreport@bkav.com` and `bkav@bkav.com`, with the VirusTotal link |
| SecureAge | <https://www.secureage.com/contact-us>, topic *False Positive* |
| Trapmine | `fp@trapmine.com`. It flags even an empty Tauri app and may no longer be looked after |

Afterwards let VirusTotal analyse the file once more.
