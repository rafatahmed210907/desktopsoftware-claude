crates/app/msix/
================

The package of the edition for the Microsoft Store: AppxManifest.xml is filled in
by scripts/build-msix.ps1 with the names in identity.json, which come from Partner
Center and are public in every package. Assets has the pictures for Windows.
Live since 1 January 2027: https://apps.microsoft.com/detail/9MVF1NKBSZ8Z
It has no Debloat and no Driver Updater. See docs/microsoft-store.md.
