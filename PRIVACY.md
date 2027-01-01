# Privacy

Windows All-in-One Utility has no account, no telemetry and no advertising. What it
measures, keeps and writes down stays on your PC. This page lists every case in which
one of its programs contacts another computer, and what is sent.

It is also for **Desktop Utility & Widgets**, the version in the Microsoft Store. That one has no Driver Updater, no
Windows repair, no program updates and no update check of its own, so the first four lines of the table do not happen there.

| When | Who is asked | What is sent |
|---|---|---|
| The app starts, or you look for updates (can be switched off) | GitHub (`api.github.com`, `github.com`) | A request for the newest release |
| You scan or update in Driver Updater | Microsoft, NVIDIA, AMD and Intel, and the makers of mice, keyboards and controllers that are connected | The numbers of the devices a driver is looked for |
| You repair Windows (Driver Updater > Fix tools) | Microsoft (Windows Update), by Windows itself | Which system files have to be replaced |
| You look for program updates | Microsoft's list for winget (`cdn.winget.microsoft.com`) | A request for the whole list; which programs you have is compared on the PC |
| Weather in the widgets, once you have chosen a town | Open-Meteo | The name you search for, then the coordinates of the town |
| Calendars, once you have added an address | The address you entered | A request for that calendar |
| iCloud in the widgets, once you have signed in | Apple (`icloud.com`, `apple.com`) | Your email and password once, to sign in (the password is never saved), then requests for your calendar, reminders and notes, and what you change in them |
| GitHub activity, once you have entered a name | GitHub | That name |
| Something plays and its lyrics can be seen: in the large player, in the motion island or as a card on your desktop (on by default since version 1.6.4; switch it off under Widgets > Panels & search > Lyrics of the song) | LRCLIB (`lrclib.net`) | Title and artist. For a browser that is the name of the video and of its channel, because it does not say whether it is music |
| A browser on the bar, or a web search | Your own browser and search engine | What you type, as in the browser |

As with any request on the internet, the other side sees your IP address.

**On the PC.** Settings, the audit log, the history of measurements, what you copied (can be
switched off), your notes and the list of apps you used last are files in
`%APPDATA%\com.rafatahmed210907.windowsallinoneutility` and `%LOCALAPPDATA%\Smooth`, or in
the `data` folder of the portable version. The version from the Microsoft Store keeps them in the folder Windows gives it under
`%LOCALAPPDATA%\Packages`, which Windows deletes with the app. You can delete them at any time; the uninstaller
offers it too. If you signed in to iCloud, the sign-in and earlier versions of notes you changed are in
`%LOCALAPPDATA%\icloud-bridge`; signing out deletes the sign-in.

**What the widgets read.** To show notifications they read the ones Windows keeps, and look for login codes
in them so that you can copy a code with one click. For the progress of a download they read
the size your browser has noted for it. For the AI limits they read the usage files of
Claude, Codex and T3 Code, if you use them. All of this stays on the PC, and each has a
switch under Widgets. Passwords, cookies and the content of pages are never read.

**Keys.** While the shortcuts of the widgets or the keyboard overlay are on, keys are looked
at to know whether one of them was pressed. Nothing that is typed is kept, logged or sent.

Questions: open an [issue](https://github.com/rafatahmed210907/desktopsoftware-claude/issues).
