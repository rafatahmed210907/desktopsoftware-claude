crates/app/src/ipc/
===================

Service functions behind the UI. The GPUI views call these directly;
arguments are still validated here (paths, plan ids, confirmation) so a
UI bug can never hand a filesystem path or privilege straight through.
