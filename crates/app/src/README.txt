crates/app/src/
================

Rust sources for the main application crate.

ipc/       Typed command surface (frontend -> Rust).
hud/       The statistics and the keys on the screen, drawn without a web view.
settings.rs AppSettings, SettingsPatch and the thread-safe store.
lang.rs    The tray menu and its hint in the languages of the app.
logging.rs Subscriber + rotating log directory.
lib.rs     run() wires everything together; main.rs calls it.
signin.rs  Start at sign-in: Run key, or an elevated scheduled task.
