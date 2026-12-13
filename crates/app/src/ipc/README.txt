crates/app/src/ipc/
===================

IPC command surface. Only commands registered in invoke_handler in
lib.rs are reachable from the WebView. Arguments are validated here;
the WebView is never trusted with filesystem paths or privilege.
