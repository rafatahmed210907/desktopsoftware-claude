Utility Updater (utility-updater.exe): main.rs runs the update flow on a
worker thread, engine.rs holds the testable logic (arguments, install kind,
safe zip extraction that keeps data\, version and process checks) and ui.rs
paints the native window. Design: docs/utility-updater.md.
Not in the Microsoft Store version (docs/microsoft-store.md).
