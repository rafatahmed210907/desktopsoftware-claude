crates/app/src/ipc/
===================

IPC command surface. Only commands registered in invoke_handler in
lib.rs are reachable from the WebView. Arguments are validated here;
the WebView is never trusted with filesystem paths or privilege.

care.rs has the commands that look after Windows: repairs, drives, hibernation, the
tasks that wake the PC, the battery, and saving or opening a settings file.
