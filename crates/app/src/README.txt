crates/app/src/
================

Rust sources for the main application crate.

ipc/       Service functions the views call (cleaner, debloat, updater).
settings.rs AppSettings, SettingsPatch and the thread-safe store.
logging.rs Subscriber + rotating log directory.
ui/        GPUI views: shell, text field, theme.
lib.rs     run() wires everything together; main.rs calls it.
