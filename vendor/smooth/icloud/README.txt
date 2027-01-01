iCloud for the widgets
======================

A helper that lets the widgets show Apple Reminders, Calendar and Notes, and sends changes back. It is off unless somebody
signs in. GPL-3.0, like the rest of this folder. iCloud is reached with pyicloud (MIT), which uses the web services of
icloud.com: Apple does not document them and may change them.

In the app: Widgets > Weather and accounts > iCloud. It looks for this folder as "icloud" next to the widgets
program; scripts\build-icloud.ps1 makes that folder with a Python of its own.

Set up by hand (Python 3.13):
  py -3.13 -m venv .venv
  .venv\Scripts\python -m pip install -r requirements.txt
  signin.cmd
Then set the folder in config.toml of the widgets, and restart them (or: utility-widgets.exe --reload):
  [feeds]
  icloud = 'C:\path\to\this\folder'

Files:
  bridge.py      the helper. The widgets start it, and it ends with them. Cards: state.json and ops\ in the folder icloud beside
                 the settings of the widgets.
  desk.py        what the panels can ask for, as one line of JSON each through its input and output
  note_edit.py   changes the text and looks of a note, and leaves the rest of it as the iPhone wrote it
  slim.py        leaves out the parts of pyicloud that are not needed, for less memory
  signin.py      sign in; the password is asked for there and never written down. The app does it with --talk

Kept in %LOCALAPPDATA%\icloud-bridge: the session (whoever has it can read the account's data), a log without titles or texts,
and the last twenty versions of each note before it was changed here.

Only on the iPhone: events with guests or attachments, locked or shared notes, adding or removing pictures and tables in notes,
places of reminders, and making or renaming lists and calendars.

Tests: test_note_edit.py and test_signin.py need no account. live_talk.py only reads. test_bridge.py and live_desk.py make labelled items in
iCloud and remove them again.