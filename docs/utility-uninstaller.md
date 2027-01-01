# Utility Uninstaller

> Only in the version from GitHub. Windows itself removes the [Microsoft Store version](microsoft-store.md).

`utility-uninstaller.exe` is a small separate program that ships next to the app, in the
installed folder and in the portable zip. Windows opens it from Settings > Apps, and there
is a button for it in the app under Settings > About.

It removes the copy it lies next to and nothing else.

## What happens, in this order

1. **It asks.** Nothing is ticked and *Cancel* is the default. *Open the app* leads back to
   the app, to undo something first.
2. **It closes the app**, by the full path of its program, so a second copy elsewhere keeps
   running. If the app runs as administrator, Windows asks for permission once. If you
   decline, it stops here and nothing has been deleted.
3. **It puts back what would stay changed without the app**, through the programs that
   changed it:
   - the app itself (`--before-uninstall`): the colours of your monitors. Digital vibrance
     stays in the graphics driver otherwise, even after a restart;
   - the widgets (`--quit`, `--restore`, `--forget`): the Windows taskbar, the glass on
     other windows, the lock screen picture and Claude Code's status line;
   - the start at sign-in, both the ordinary one and the one as administrator with its copy
     in Program Files.
4. **It deletes the app's files by their names** (`rules.rs`). It never deletes a folder
   with what is in it: another file you have put there stays, and then so does the folder.
   For the installed app the setup's own `uninstall.exe` does this first, together with the
   shortcuts and the entry in Installed apps.
5. **Your settings stay** unless you tick the box. Then they go to the Recycle Bin, never
   away for good.

## What it leaves alone

- What you changed in Windows with the app: removed apps, startup programs, services, power
  plans, drivers. Undo those in the app first, under Activity. The way back is part of the
  settings, so keep those if you may want it later.
- Another copy. If you remove a portable copy while the app is also installed, the installed
  one keeps its widgets, their settings and its start at sign-in.
- A folder without `uninstall.exe` or `portable.flag`, such as the output of a build.

## How it deletes itself

A program can't delete itself while it runs. It copies itself into a new folder in the temp
folder and starts that copy, which waits for the first one to end. At the very end a hidden
`cmd` removes that folder.

`utility-uninstaller.exe /S` asks nothing and keeps the settings. Its exit code is 0 if
everything is gone.
