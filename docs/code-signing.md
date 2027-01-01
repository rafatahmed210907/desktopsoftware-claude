# Code signing policy

**From the Microsoft Store:** [Desktop Utility & Widgets](https://apps.microsoft.com/detail/9MVF1NKBSZ8Z) is
signed by Microsoft. It has no Debloat and no Driver Updater, see [microsoft-store.md](microsoft-store.md).
The rest of this page is about the files on GitHub.

**State:** the programs are not signed with a code signing certificate yet. We plan to apply
to the [SignPath Foundation](https://signpath.org/), which signs open source projects free of
charge. Until then Windows shows "Unknown publisher", and some antivirus programs are more
careful than they need to be.

## How a release is made

1. Every release is built by [GitHub Actions](../.github/workflows/release.yml) from a tag on the branch `main` of
   this repository, with all tests. No release is built on a private PC.
2. `SHA256SUMS` lists the hash of each file and is signed with an Ed25519 key. The updater
   checks both before it installs anything.
3. A signing request for a certificate would be made by the same workflow and approved by
   hand for each release.

## Who does what

| Role | Who |
|---|---|
| Author (may change the source) | [rafatahmed210907](https://github.com/rafatahmed210907) |
| Reviewer (of changes others propose) | [rafatahmed210907](https://github.com/rafatahmed210907) |
| Approver (of each signed release) | [rafatahmed210907](https://github.com/rafatahmed210907) |

## What would be signed

| File | From | License |
|---|---|---|
| `windows-all-in-one-utility.exe`, `utility-updater.exe`, `utility-uninstaller.exe`, the setup | this repository | Apache-2.0 |
| `utility-widgets.exe` | [Smooth](https://github.com/fursonek/smooth) with our changes, in `vendor/smooth` | GPL-3.0 |

`utility-widgets.exe` is a changed version of another project. SignPath signs such a program only
under conditions of its own (a visible fork, and signed releases of the original), so it may have to
stay unsigned inside the signed setup. That has to be cleared with them.

## Privacy

What the programs send, and to whom: [PRIVACY.md](../PRIVACY.md).
