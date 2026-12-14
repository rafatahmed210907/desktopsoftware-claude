crates/app/
===========

Main application crate: the GPUI desktop shell, service functions, settings,
logging and telemetry wiring.

Layout
------
src/lib.rs          App wiring (GPUI application, services, snapshot hand-off).
src/main.rs         Binary entry point.
src/ui/             GPUI views: app shell (app.rs), text field (input.rs), theme.
src/ipc/            Service functions the views call (cleaner, debloat, updater).
src/settings.rs     JSON settings persistence.
src/audit.rs        Append-only audit log.
src/logging.rs      Rotating file logging.
src/telemetry.rs    Metrics sampler thread and SQLite writer thread.
