crates/app/
===========

Main Tauri application crate: WebView2 shell, IPC commands, settings,
logging and (in later phases) metrics, cleaner, debloat and updater.

Layout
------
src/lib.rs          App wiring (Tauri builder, plugins, setup).
src/main.rs         Binary entry point.
src/ipc/            Typed commands exposed to the frontend.
src/settings.rs     JSON settings persistence.
src/logging.rs      Rotating file logging.
tauri.conf.json     Window, security/CSP and bundler configuration.
capabilities/       Tauri ACL: the frontend gets no shell/filesystem access.
msix/, icons-store/, tauri.store.json
                    The edition for the Microsoft Store (docs/microsoft-store.md).
