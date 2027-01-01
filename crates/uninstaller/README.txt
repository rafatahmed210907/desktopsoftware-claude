utility-uninstaller.exe: removes the installed or the portable app it lies next
to. rules.rs says what belongs to the app and may be deleted, steps.rs does the
work in an order that breaks nothing, system.rs talks to Windows, and dialog.rs
shows Windows' own dialogs. Design: docs/utility-uninstaller.md.
Not in the Microsoft Store version (docs/microsoft-store.md).
