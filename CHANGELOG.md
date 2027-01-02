# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
project adheres to [Semantic Versioning](https://semver.org/).

## [1.6.5] - 2027-01-02

A hotfix for 1.6.4: it repairs what you have found, and brings some of your wishes along, on GitHub and in the Microsoft Store.

### Added

- **Motion island**, asked for by RrfKey:
  - *Out of the way of the pointer*: the small pill goes while the pointer is on it, so that you can click what is under it.
  - The small pill and what opens from it each have a size of their own.
  - Long titles pass by instead of being cut.
  - *Parts of it*: eight switches, for the bars beside the song, the artist, the volume, the tabs and more.
  - With several players, a button changes to the next one: in the island, in its pill and in the pill on the bar.
  - On a laptop it shows the brightness of the screen when a key changes it, instead of the indicator of Windows. Asked for by simaovc32.
- **Alt + Tab: a slider for the size of the windows** in Cover flow and Flip 3D, up to twice as large. Asked for by simaovc32.
- **The settings window of the widgets can be moved**: take it by an empty place, also to another screen. It has every option of the app now, such as
  *Combine widgets*, the greeting and the size of each widget, and its search finds options that are hidden because another one is off.
- **Choose whose music is shown** (Widgets > Panels & search): every app that has played something gets a switch, for the widgets and the motion
  island. Or paste the link of a website, and its music and lyrics stay out while the rest of the browser is still shown. Asked for by nosamayy.
- **The pinned folders of File Explorer** are in the menu of its button on the bar. Asked for by xCassidi.
- **Hold a file over *Show desktop***, and the desktop comes, so that you can drop it there. Asked for by lucabandicot.
- **A search bar in all three styles of Alt + Tab**: typing has always found a window, and now one can see it.
- **The widgets on the bar have the same space above and below**, and a slider sets how much (Widgets > Bar > *Place*). Asked for by itMax86.
- **Desktop cards**: a right click aligns a card with the middle or an edge of its screen. Asked for by itMax86.
- **Quick settings**: an eye shows the Wi-Fi password while you type it, and the Bluetooth list has a *Refresh* button like the one for Wi-Fi.
- **Music bars**: they follow what you hear, or move by themselves without anybody listening. Asked for by RrfKey.
- **The download ring for other browsers**, such as Vivaldi or LibreWolf. Choose the program, and the app checks whether it can read its
  progress. The line under an icon is gone while there is a ring around it. Asked for by RrfKey.

### Changed

- **When an option moves, the app says where it is now**: on the page where it was, and in this changelog.
- *Start with Windows* of the widgets is in the settings of the app now, below the one of the app itself. It is on once you turn the widgets on.
- *Use the task manager of Windows* is with the task manager under Bar now.
- *Hide when idle* for the keyboard overlay and the statistics is in one place now, with the rest of idle mode under Widgets, Desktop.

### Fixed

- **Idle mode with *Wake only by a click or a key*** sometimes did not wake. It missed short taps, keys such as Windows, and everything while a program
  that runs as administrator was in front.
- **The processor in the Task Manager of the widgets and on the dashboard is the same as in Windows now.** On some PCs it said 70 to 80 % with
  nothing running: it was told from the idle time in cycles, which those processors do not count while they sleep. On Windows 10 the widgets
  use its own formula for the total, and the list adds up to the number above it. The Processes page of the app counts the programs of Windows itself, too. Found by renzherebro.
- **The memory panel of the widgets said that the widgets take 3 to 6 GB.** They never did: what you started from the bar and runs without a window,
  such as Steam or a browser in the background, was counted as ours. Now each program is counted for itself. Found by divenolabs and MHammad24.
- **Wi-Fi and Bluetooth in quick settings did nothing** where *Radio control* is off in the privacy settings of Windows. Windows says no
  without an error there. Now you are told, and the right page opens. Found by MonibAitAli.
- **Night light switches right from quick settings** and shows whether it is on. Before, it opened the settings of Windows, as the edition from the
  Microsoft Store still does. Found by VaishnaV1010.
- **The cards for an idle PC could stay on the desktop** after a click on the note. In idle mode nothing can be written or changed any more: a
  click only wakes the PC.
- **Panels and the settings of the widgets keep their size** when a full bar gets smaller to fit. Before, all of it became small.
- **The shadow of the bar is even**: no bright boxes between the widgets, no line below them, and it follows each shape. Found by RrfKey.
- **The whole row is in the middle** with *Keep the apps in the middle* and *Widgets at the edges* off, with the button for the desktop in it and the
  same gap everywhere. Found by RrfKey.
- **Discord: "deafened" turned into "muted" by itself** after a moment, and a call could be muted again when another program began to record. Found by
  SadmanHadi.
- **A shortcut that leads nowhere for a moment**, as while a browser updates itself, gets the icon of its window on the bar instead of an empty page.
  Found by NilanjanChowdhury16.
- **Fixes by rkdwnstj0217**, who read the code and sent them in:
  - *Windows in other languages*: the names of the power plans and messages of Windows are readable, a missing graphics driver is noticed, devices
    that are only software are left out, and the app says when a drive needs administrator rights.
  - *Cleaner*: a temporary folder that was set by hand to one with your own files is not cleaned, nor is the folder of the app itself.
  - *Debloat*: a tweak that fails halfway is taken back as a whole. The number on the dashboard leaves out the apps, which only come back from the Store.
  - *Driver Updater*: a driver is only replaced once it is saved, or with a restore point. The names of the game components are no longer cut.
  - *Startup* opens on an account where nothing starts by itself, and no longer lists a hidden file of Windows.
  - A temperature that always says the same, such as 16.9 °C, is no longer shown as the one of the processor.
- **The bar could be distorted after the screen was off**: narrow app icons, and the button for the desktop on top of the clock. Now everything is put
  in its place again once the screen is awake. Found by itMax86.
- **The buttons below the earlier notifications in the motion island were cut off** when there were five of them. Found by Alex-2030.
- Large pictures the widgets have shown are let go sooner.

### Security

- Stricter checks where the app puts things back or cleans up while it runs as administrator. Backups of drivers and firewall rules are in
  `C:\ProgramData\Windows All-in-One Utility` now, where only administrators can change them. Older ones are brought over.
- Newer versions of the packages that Dependabot named. None of those problems could be used against the app.

## [1.6.4] - 2027-01-01

Your wishes and bug reports of the first day with 1.6.3. Thank you all for writing them down so well.

### Added

- **A temperature widget for the bar**: the graphics card, and the processor while a program runs that tells it. A click shows the
  drives as well. Asked for by meinhoonkhushal.
- **Left, middle or right for every widget** (Widgets > Bar > Place, with *Widgets at the edges*): also Start and your apps. Thanks to itMax86.
- **Tray icons as you like them**: the pinned ones, those with an arrow that opens the others, or only one small button. Thanks to
  New-President and SadmanHadi.
- **See a window before you click it**: point at an app, then at one of the small pictures, and that window appears in its place, also when
  it is minimised. Thanks to Alex-2030.
- **More rest while you are away**: hide the bar, hide the mouse pointer, and wake only by a click or a key instead of every movement of the
  mouse. Three switches under Widgets > Desktop & lock screen. Thanks to itMax86.
- **Use the task manager of Windows**, also by a click on its widget: a switch for everybody who likes that one more, or has another program in its place. Thanks to New-President.
- **The network and the volume icon can open all of quick settings**, each with its own switch. Thanks to renzherebro.
- **FPS in the overlay without administrator rights and without RivaTuner**: give your account one permission on the Overlay page, once, and our
  own counter works. Also in the edition from the Microsoft Store.
- **CPU temperature from Core Temp and HWiNFO**, too, not only from MSI Afterburner: keep one of them running and it shows in the overlay and the
  widgets. The Overlay page says so where it is missing.
- **Hide the banners of Windows** (Widgets > Notifications): see each notification once, in the motion island or the pill. Alarms, reminders and
  calls keep theirs, because only those buttons can answer them. Not in the edition from the Microsoft Store. Thanks to RrfKey.
- **Previews in "More apps"**: point at an app there and its windows appear, as on the bar. Thanks to RrfKey.
- **Deafen**: in a voice chat one button mutes your microphone and the call.
- **One panel for everything** (Widgets > Bar): the clock opens music, timer, kept things, to-dos, calendar and notifications together, the
  greeting leaves the bar, and Start grows out of the apps. Your greeting can come now and then instead, on the clock or in the motion island: every
  so many minutes, when the mouse comes to the bar, or when the bar comes back. Thanks to RrfKey.
- **A shortcut on the desktop** for the edition from the Microsoft Store, on Windows 11. Windows makes it with the installation and takes it away
  with the app.
- **Small updates**: from this version on, Utility Updater downloads only what has changed and builds the new version from yours, about 1 to 3 MB
  instead of 8 to 10. Each file is compared with the signed release before it is used, and if anything does not fit, the whole download follows as
  before. You will see it with the first update after 1.6.4.
- **Keep the mouse off the bottom edge** (Widgets > Bar), for who also uses another taskbar program whose bar comes out there and covers this one.
  Thanks to reasealf for finding out how.
- **A dot on the button of the tray icons** when a program behind it has sent a notification. Thanks to New-President.

### Changed

- **The motion island always has its buttons**: during a call or a download you still get to your music, your notifications and today. Thanks
  to Alex-2030.
- **Larger previews of windows in their own shape**, with less around them: a tall window is tall, a wide one wide. Thanks to RrfKey.
- **Lyrics are on from the start.** While they can be seen, the title and artist of what plays go to [LRCLIB](https://lrclib.net), and the
  [privacy text](PRIVACY.md) says so. Who had them off keeps them off. The motion island has a switch of its own for them.
- **Lyrics move like in a music app**: the next line grows and slides into its place while the last one gets small, in the large player, in the
  motion island and on the desktop, and the light runs evenly through each word, as fast as the song is sung. The island gets as wide as the line. Thanks to Alex-2030.
- **Open windows disappear while you are away**, when the background is blurred: only your wallpaper and your widgets are left. A switch brings
  the old look back.
- Muting yourself in Discord uses its own shortcut, so the others in the call see it, and your microphone stays on for everybody else. For
  other voice programs only what they record is muted.
- What builds a release on GitHub is up to date. Thanks to Augus1217.

### Fixed

- **The tray icons could be missing on small screens**: when the bar was too full, they were among the first to go. Now they fold into one
  pill and stay. Found by bruno90x.
- **Combined widgets follow *Floating panels***: their panels open above the bar as well. Thanks to itMax86.
- **One of several combined widgets could keep a background of its own.** Thanks to New-President for the very good report.
- **The screen could stay on** although Windows was told to switch it off, while the widgets did something by themselves. And where only a click
  or a key ends idle mode, a mouse that moves a little no longer keeps the screen and the PC on: idle mode follows the times of your power
  plan. A film, a game or a program that needs the PC still does. Thanks to itMax86.
- **The load of the processor is right, for each program and for all of them**: in the task manager of the widgets, on the bar, on the Dashboard and
  under Processes. It is counted in cycles now, like in the Task Manager of Windows. Before, a program with steady short work could show 0 % in
  one second and 21 % in the next. Thanks to renzherebro for not letting go.
- **Buttons under the row with *Reset to default* could be clicked through it** on the pages of the widgets: what scrolled below it lay above
  it, and a click hit that instead.
- **Less work in the background**: the load of the graphics card for the history takes a third of the time, the overlay asks the card only for the
  values it shows, and idle mode no longer looks at every key many times a second.
- **The task manager of the widgets counts what belongs to an app with it**, such as its service, as the one of Windows does.
- **Minimised windows show their last picture** in the previews, not only an icon. Found by RrfKey.
- **"More apps" closes when nothing is left in it.** Found by RrfKey.
- **Notifications of the Clock** said `ms-resource:TimerDoneText`, and now what they mean. Found by RrfKey.
- **With *Hide the bar*, the blurred background was gone with the bar**, and the open windows stayed where they were.
- **The edition from the Microsoft Store always runs as an app**, also when it is started by its shortcut on the desktop. Otherwise the widgets
  could stay on the screen after the app was removed.
- **Removing the app while idle mode had hidden your desktop icons** left them hidden. They were never lost, only invisible. Everything is given
  back now when Windows removes or renews the app.
- **The blurred background did not come while music played** in a browser, even in a minimised one, as soon as a call or another program kept the
  display on. Now only a video that can be seen holds it back. And windows that are always on top no longer stay above it.
- **The search for lyrics could wait a whole minute** after one failed question, also when that was for the song before. Now it asks again after
  three seconds.
- **Lyrics of a music video came too early or too late.** The video of a song often begins later than the song on the album. The times of the video
  are used now where the library has them, and among several the ones that most agree on.
- **Muting Discord could undo itself at once.** Thanks to Alex-2030.
- **Programs started from the bar worked in the folder of this app**: they could leave their own files there and keep it from being updated.
- **Old log files are deleted** after 14 days, and the list of actions has a limit. Before, both only grew.

## [1.6.3] - 2027-01-01

The app speaks nine languages, each widget on the bar looks the way you want, and Windows itself can be repaired. Most of it was asked for
by you on GitHub: thank you.

### Added

- **Your language**: the whole app in English, French, Spanish, German, Italian, Portuguese, Japanese, Korean or Chinese. It asks on the
  very first start, and Settings > Language changes it at any time. The changelog, the setup, the updater and the uninstaller are still in
  English. A word that sounds wrong? Please [tell us](https://github.com/rafatahmed210907/desktopsoftware-claude/issues).
- **An editor for the widgets on the bar** (Widgets > Bar): click a widget and set its size, padding, spacing and corner radius with
  sliders. The picture shows it while you slide, and your desktop changes when you save. Thanks to Soumesh-Kundu for the idea.
- **Arrange quick settings** as on a phone: the pencil in the panel, or a right click on a tile, opens the edit mode. Drag a tile onto
  another one to switch their places, take one away with the minus, make it large with its corner, and bring it back with *Add a tile*.
  The app has the same list under Widgets > Bar. Thanks to jzzzb for the idea.
- **Keyboard language** in quick settings, when Windows has more than one. Thanks to jzzzb.
- **Scroll anywhere on the bar to change the volume**, with your own step and, if you like, only while Ctrl is held. A middle click on the
  volume icon mutes. Each has its own switch under Widgets > Bar. Thanks to New-President for the idea.
- **Repair Windows** (Driver Updater > Fix tools): DISM and SFC as one step, with its progress and a plain result. *Fix network failure* can
  also reset the proxy of Windows and the firewall rules, which are backed up first. Thanks to New-President for all of this group.
- **Check a drive for errors and optimize it** (Disks & health): CHKDSK while you work, a repair at the next restart if it finds something, and
  TRIM or defragmentation, whichever fits the drive. The memory test of Windows and the state of memory integrity are there, too.
- **Hibernation, tasks that wake the PC, and battery health** on the page of the power plans.
- **More tweaks**: seconds on the taskbar clock, Aero Shake, Num Lock at sign-in, Game Mode and GPU scheduling, each with Revert.
- **Seconds for the clock on the bar.**
- **Move to another PC** (Settings): your tweaks, widget settings and power plan in one file, with a preview before anything changes. Your
  name, accounts, calendars, notes and pictures are not in it.
- **Quiet hours**: between two times of the day new notifications wait by themselves. By Cozmorry.
- **Tips on the icons beside the clock**: the name of the network, the volume, the battery. By Cozmorry.
- **Every icon beside the clock opens its own page**: network, sound, power, and a new one for the microphone, which says who is
  listening and mutes all microphones with one switch.
- **The panel of the performance overlay (Alt + W) has two tabs**, *Performance* and *Keyboard & mouse*, each with its own switch. The new
  one sets size and place of the keys and the mouse, right over your game.
- **Lyrics in the motion island** have their own switch on its page.

### Changed

- **The list of the widgets on the bar keeps its order** when you switch one on or off (Widgets > Bar), and the switches stand closer to
  what they belong to.
- A release can only be made from the branch `main`. Work on the next version, also that of contributors, comes together on a branch of
  its own first.

### Fixed

- **Keys on the screen that stayed lit** after they were let go, above all while the PC was busy. They go out every time now.
- **The processor load in the widgets was too high** on Windows 11 23H2, above all on laptops: 39 % where Windows says 15 %. It is measured
  as the Task Manager does it now. Thanks to renzherebro.
- **The bar no longer lies on the Windows taskbar** when you try the widgets beside it or don't let them replace it: it stands above it now.
  A taskbar that comes back by itself is hidden again. Thanks to reasealf.
- Wi-Fi without the location: Windows hides the networks around you then, but your saved ones are now there and can be joined, and
  one click opens the full list of Windows.
- The volume in the motion island is that of the player or browser that plays, also for Firefox and the media player of Windows, and
  when it plays on another output.

## [1.6.2] - 2026-12-31

Hotfix for 1.6.1, and a huge debloat of the app itself: it is much more lightweight now, with lots of fixes for its use of memory
(RAM). In our tests the app with both overlays on went from 158 MB in the tray to 3 MB, the widgets at rest from 20 MB to 9 MB, and the
window on the page of the widgets from 306 MB to 182 MB.

### Changed

- **Lighter on every PC**, above all on laptops and older ones. Nothing was taken away for it:
  - *Window glass* is for the programs of Windows now. Until 1.6.1 every program had it, although only 2 to 3 % showed
    through, and Windows had to draw each of them as something see-through. If you want it for all of them, choose *All apps* under
    Widgets > Window glass.
  - Glass that lies under a solid colour, such as the bar beside a maximised window, is no longer blurred behind it.
  - The bars of the music move in steps, and a long title passes by twice and then rests. Both kept the screen busy for as long as
    a song was there.
  - With battery saver, or when you use the PC from another one, the widgets take a still picture for their glass and the bars of the
    music stand still.
  - What Windows does not tell of is looked at less often, and hardly at all while the display is off or the PC is locked.
  - **The performance overlay and the keys on the screen are drawn by the app itself.** They were a small web page, and for it the
    browser engine of Windows (WebView2), over 100 MB, stayed for as long as one of the two was on. Now it is there only while
    the window of the app is open. They look the same, and are no larger than what they show.
  - The browser engine goes ten seconds after you close the window to the tray, not after three minutes.
  - The library of NVIDIA is loaded only while something shows its values. It took
    more than half of what the app needed at rest, and never goes again once it is there.
  - The window of the app needs less while it is open: the previews of the widgets are kept once and in the size they are shown in,
    and the browser engine clears up sooner. On the page of the widgets that is some 120 MB less.
  - The widgets clean up after themselves also while a panel is open. Start with all apps left some 15 MB behind that nobody needed.
  - What is left over from the start of the app and the widgets is given back to Windows once they rest.
  - The cards in the app have no blur of their own any more. Nobody could see it, as they lie on a soft background.
  - The app writes its history to the disk once a minute, not every second.
  - On laptops the graphics card is not asked for its values while nobody looks at them, so that it can sleep.
  - The app lets go of the last disk scan when you leave its page.
- **Cleaning is much faster** with large files: they are moved without being read first. The number on the dashboard comes
  one folder after the other, so an old hard disk is not busy for minutes.
- The part for drivers is called **Driver Updater**. Its old name is also the name of a program by another company.

### Fixed

- The task manager showed the memory of the browser engine as if it was that of the app. It has a line of its own now, below the app.
- **The colours of a wallpaper that moves stayed** after you had quit Wallpaper Engine or Lively, until the next start. The widgets
  look now whether such a wallpaper comes, changes or goes, and whether a slideshow of Windows has gone on.
- **The settings of the widgets stay open** until you close them. A click on the bar or another panel took them away.
- **The motion island** has the colour of the app when a window fills the screen, as the bar does. It kept that of the wallpaper.
- **Dropping one app onto another in Start** made a folder at once, also by mistake. Now you hold it there until you see the folder.
- **The clock opens its own panel**, the calendar with your notifications, right above it. With the greeting pill switched off
  it opened the panel of that, in another place. A small house in it leads to the music, the timer, what you kept and your to-dos.
- **Bluetooth headphones and speakers** can be connected and disconnected in quick settings. The list only showed them. Without
  a Bluetooth adapter it says so and no longer leads to the settings of Windows.
- **False alarms of antivirus programs.** Eight readers went through all of the code for what makes scanners look twice. There
  was nothing harmful in it, but some things were done in ways that malware uses, too, and are gone:
  - Setup no longer starts hidden commands to see whether the app is running, and starts nothing at all on a first install.
  - The uninstaller no longer deletes itself with a hidden command.
  - The task manager can no longer write the memory of a program to a file. That of Windows still can.
  - The widgets no longer contain the updater of the original, which was switched off, and no longer look into the settings of browsers
    to place a window.
  - PowerShell is started with the rules Windows has for it.
  - All programs say who made them and that they start without administrator rights.
- **Turn off telemetry** in Debloat also stopped Microsoft Defender from sending suspicious files and switched off error reports, without
  saying so. It does neither any more. If you have used it, take it back once and apply it again.
- **The widgets, the updater and the uninstaller** did not start on a PC without the runtime of Visual C++. They bring it along now.
- Safer while the app runs as administrator: updates are installed with the rights of the user, the tools of Windows are started from the
  folder of Windows, and a changed note in quarantine cannot reach files elsewhere.
- **Notifications in the motion island** lost their last letters, even with two words.
- **Quick settings vanished a second after they opened** on some laptops: only a strip at the height of the bar was
  left until the next click. The same could happen to every panel that grows out of the bar.
- **Network and Bluetooth in quick settings** closed the whole panel, or claimed to be on, on a PC without Wi-Fi or Bluetooth. Network
  now opens a page that shows the connection.
- **One error on a page emptied the whole window**, with its close button gone, too. Now only that page says so, and you can try again.
- **OneDrive** is in the disk scan. Its folders look like links to other places and were left out. Files that are only online still are: they
  take no room, and nothing is downloaded.
- The Quarantine page no longer freezes the window after a large clean.
- **Windows 10**, which was treated as a poor relation of Windows 11:
  - The widgets have the typeface of Windows 10 instead of whatever came first, and the icon for memory is no longer an empty box.
  - The bar and the panels no longer start with a black background, and the idle screen no longer uses glass that Windows 10 cannot draw.
  - The window of the app is there at once in its own colour. It was an empty, see-through frame until the page had loaded, and had a tint
    with nothing behind it.
  - Debloat offers only what Windows 10 has. Some fourteen tweaks for Windows 11 turned green and did nothing. *News and interests* has
    the right switch now.
  - *Mica* and *Live* glass are not offered where they cannot be shown. The background of the app holds still.
  - Setup says so when Microsoft's WebView2 is missing, and opens the page for it.

### Added

- **A widget for the graphics card** on the bar: its load with a small graph. A click shows its memory, its temperature and the
  programs that use it the most.
- **Which programs use the graphics card** in the task manager of the widgets, under Processes, Details and Users.
- **Drag a file over an app on the bar** and its window comes to the front after a moment, so that you can drop it right there. With
  several windows you choose one by its picture. Dropped on the app itself, the file opens with it.
- **The changelog leads to what is new.** *Go there* opens the page and lights the option up, each time you click it.
- **Long notifications open by themselves**, so that you can read all of the text: in the pill, at the top of the screen and in the
  motion island. They also stay a little longer. The switch is under Widgets > Notifications.
- **Displays in quick settings**: this screen only, the same on both, more room, or only the other one, as with Win + P. Casting
  to a TV is there, too.
- **Widgets at the edges**: the apps and the greeting stay in the middle, the rest of the bar goes to the left and the right edge.
- **Earlier notifications in the motion island**: a tab with the last five, and the way to all of them.
- **The task manager on the bar** can have a column for the graphics card, and you choose the columns and their order.
- The icons of programs in the background can be folded in quick settings.
- **New options glow after an update**: the section with their number, the page, and the option itself, until you point at it or use it.
  You can switch that off in Settings.

## [1.6.1] - 2026-12-30

### Added

- **A large player with lyrics.** Click the letters beside the music in the home panel or in the
  motion island: the cover or the picture of the video, all buttons, and how loud that player is.
  With lyrics switched on, the line that is sung is large and its words light up one after the
  other; click a line to go there. The motion island shows the line, too. It works with whatever
  plays, in any browser and in Spotify, Apple Music, Media Player and others. The words come from
  [LRCLIB](https://lrclib.net), which gets title and artist, so this is off until you switch it on,
  and not every song has them. For everything else, a button turns on the live captions of
  Windows 11, which write down what is said in any video.
- **App folders, as on a phone.** In Start, drag one app onto another and they become a folder;
  drag others into it, drag them out over its name, and click the name to change it. That works for
  the pinned apps and in *All apps*, where folders come first. On the
  desktop, right-click a shortcut and choose *Create a folder with this app* (in the new menu of
  Windows 11 it is under *Show more options*); with several selected, all of them go into it. The
  folder takes the place of the app, is as large as an icon, and shows small pictures of what is in
  it. Drag more shortcuts onto it: it swells, and the app goes to its place. A click lets the folder
  grow into a small window, and it shrinks back into its icon when you close it. Drag an app out of
  the window to have it on the desktop again; the last one takes the folder with it. You can move the
  folder like any icon, and folders disappear and come back with the icons when the PC is idle. Other
  files stay where they are.
- **A music button on the bar.** The cover as a round button with the bars of the music on it, next
  to the one for voice chats, there only while something plays. It opens the player. Switch it on
  under Widgets > Bar; if the motion island shows your music, it is there already.
- **Apps you used last come first**, in Start and in the panel of the search button, and a little
  higher among what you search for. The list stays on your PC and can be switched off.
- **The motion island goes to any edge of the screen.** Drag it to the top, the bottom, the left
  or the right, wherever along that edge you like, so it no longer covers tabs or the close
  button of a maximised window. Or choose the place under Widgets > Motion island.
- **A tall motion island.** At the left and the right edge it stands upright, and music and the day
  open as a tall card. You can also have it tall or wide at every edge.
- **Lyrics on the desktop.** Large words of the song as a card of the desktop, also while the PC is
  idle. The switch is under Widgets, *When you are away*.
- **Take the pill and the clock off the bar.** The greeting, the weather, the symbols for network,
  sound and battery, and the date each have a switch under Widgets > Bar. The place goes to your
  apps. Without the pill, notifications, screenshots, the volume and a running timer still show for as
  long as they are needed.
- **The clock has its own panel**: the calendar, your appointments and your notifications. The pill
  keeps music, timer, copied things and to-dos. Until now both opened the same.
- **Choose which screens go idle**: all of them, or only those you pick, under Widgets > Desktop & lock
  screen. The others stay as they are, and a film there no longer keeps the picked ones awake. The desktop
  icons do what the main screen does. The lock screen is always on the main one: Windows allows no other.
- **Keep the Start menu of Windows.** With this switch the Start button and the Windows key open the menu
  of Windows; searching and all other shortcuts stay with the widgets. Under Widgets > Bar.
- **Your own icon on the Start button**: Smooth, Windows, dots, or any picture. Under Widgets > Bar,
  or with a right-click on the bar.

### Changed

- **Much less memory in the tray.** Three minutes after you close the window to the tray, the
  app lets go of its page and the memory it needs. When you open it again you are on the same
  page, and the charts show the last minutes. It waits while something still runs or a change
  is not saved. Started with Windows in the tray, it does not load the page at all.
- **The widgets give memory back more often**: after the start, after idle, after the motion island and
  every few minutes, not only after a panel was closed. The app in the tray hands back what its page has used.
- **Faster deleting to the Recycle Bin**, above all for large folders and many files. You can
  restore everything from there as before.
- The performance overlay loads only its own part of the app.
- In the task manager of the widgets the app and its widgets are one entry, with one line for each when it is opened.
  Their small helpers count in those; under *Details* every process is listed as before.
- The sliders for the sound and the brightness in quick settings say how much it is, in percent.
- The Start button and the Widgets section have the icon of
  [Smooth](https://github.com/fursonek/smooth) again.
- File Explorer has more colour with a dark wallpaper, and no more rings and blocks in it. Discord
  and other apps with colours of their own are no longer tinted by the glass.
- `utility-updater.exe` and `utility-uninstaller.exe` say in their properties what they are and who
  they are from.

### Fixed

- **Late notifications in the widgets.** New ones show within about two seconds again.
- A click on a notification of Discord and similar programs opens the right chat.
- **Restart** in the widgets could shut the PC down instead. It now always asks Windows for a
  restart, also when an earlier shutdown was still waiting for a program.
- **The bar and the taskbar of Windows no longer take turns** for some seconds after signing in,
  after a restart of the widgets and after an update.
- **Idle with a window open.** Any program that kept the screen on, such as a call in Discord, stopped
  the widgets from hiding the windows. Now only films and games do. Coming back is immediate.
- **Folders on the desktop** are there the moment they are made, also while the desktop itself is in use, and
  the icon of the app that went into them is gone at once.
- **The bar and the settings of the widgets vanished** for some after a click on the empty desktop, until
  another window was clicked: a program that lays something invisible over the whole screen was taken for a
  game or a film.
- **Settings of the widgets in idle.** Their window, or a panel that was open, stood among the widgets
  while nobody was there. It closes now, and the settings are back when you are.
- **Alt+Tab** showed the switcher of Windows now and then. When that happens, it is closed at once and
  ours opens in its place.
- **Touch screens.** The bar, its panels, the motion island and the widgets on the desktop answer
  to a finger: tap, hold for the right-click menu, and swipe to scroll.
- **Wallpaper Engine and Lively.** The glass of windows and the background of Alt+Tab show the
  wallpaper that is really there, not the one set in Windows.

## [1.6.0] - 2026-12-29

### Added

- **Motion island.** A tiny black pill at the top of the screen for what goes on right
  now, with icons only: the cover and its bars, a ring, a dot. When something is new it
  grows for a moment and says what, then shrinks again; or you let it show names all the
  time. It knows music, calls, voice chats, timer, downloads, messages and login codes,
  appointments, headphones and other batteries, AI agents, the camera and the volume.
  Two of them share the pill, two more hang beside it, and with nothing to show it is
  gone. Click it or rest the pointer on it and it opens: the cover and the buttons of
  your player next to the week and the next appointment, or a card for the call, the
  download or the message. A slider there makes only that player louder or quieter, with a
  button to mute it. You choose whether it is there while something runs, always, or
  only for some seconds when something is new, and then slides up behind the edge. What it
  shows moves up from the bar and comes back when you switch the island off. It is off
  until you switch it on, in Minimal control or under Widgets > Motion island, where each kind of news has its own switch and samples show
  you what it looks like. Games and videos in full screen are left alone.
- **A calm screen while you are away.** After some seconds without a key or the mouse your
  desktop icons fade away, your widgets come in, and everything behind them is blurred, open
  windows too. The keys on the screen and the performance overlay can leave as well. The first
  touch brings it all back. Each has its own switch and one time counts for all, in the card
  *When you are away* in the Widgets section. Icons are only hidden, never moved, so each
  comes back exactly where you put it; you can also keep them hidden all the time. The blur
  stays away while a video plays, in games and in full screen.
- **Widgets on the desktop.** Cards on your wallpaper, behind all windows: the day in very
  large letters, a clock with seconds, a calendar, your to-dos to tick off, notes you
  type right on the card, weather, music, system values, batteries, power buttons and photos. Three
  sizes, four backgrounds, on any screen. You find them under Widgets > Desktop & lock screen;
  Minimal control has a switch for them.
- **An editor for them** that shows your screen with your wallpaper: drag the cards, or move them
  with the arrow keys, and your desktop follows. You can also arrange them on the desktop
  itself, with a right-click on a card. An X in the corner removes one.
- **The same on the lock screen**, as part of its picture. Yours is kept and comes back when
  you switch it off. It needs a picture of your own there: with Windows Spotlight nothing is changed.
- **The widgets take over much of [Smooth 0.7.0](https://github.com/fursonek/smooth/releases/tag/v0.7.0).**
  Badges on the icons of apps for unread messages, and a line for how far a copy or a
  download is. 38 languages instead of 16. The search forgives a slip of the fingers, knows
  accents and more ways to write a sum, a date or a timer. Weather hour by hour, towns with
  their region. A click on a notification goes to the right conversation. Access keys you
  copy are not remembered. Repeating appointments, login codes, Bluetooth, Wi-Fi, tray
  icons and sleep with Modern Standby work in more cases, and notifications no longer
  keep Windows writing to the disk.
- **Combined widgets.** Put several widgets of the bar into one pill, each its own section:
  disks, memory and processor, for example, or any others, in up to four pills. Click a
  section and its panel grows out of the pill; click the next one and it slides in from its
  side. Under Widgets > Bar.
- **Steam on the bar.** A widget with the covers of your games: the installed ones, a
  click starts one, and every other one you have played, which opens in Steam to install it.
  Those you played last are below, a running download is shown at the top, and three buttons
  open Steam's downloads, Big Picture and Steam itself. It reads what Steam keeps on your PC
  and asks nothing on the network. Without Steam it isn't there.
- **Downloads on the bar.** A new widget shows a running game download with its
  progress, and a panel with the cover, speed, time left and a graph. It works best
  with Steam and the Microsoft Store; other launchers and browsers show what can be
  known of them. It takes no room while nothing downloads, and tells you when one is
  ready.
- **Download ring around your browser.** Its icon on the bar gets a ring that fills with
  the download, then says 100%. For Edge, Chrome, Brave, Opera and Firefox and files in your
  Downloads folder. Under Widgets > Bar and in Minimal control.
- **Voice chat on the bar.** A small round button that is only there while you are in a
  call on Discord, TeamSpeak, Teams, Zoom, Skype or Slack. It is pale green while the
  microphone is on, bright green while you talk and crossed out while you are muted. On
  Discord it shows the same as Discord's own icon, also when you mute or deafen yourself there.
  Its panel has the time, a level meter, the volume of the program and *Mute microphone*.
- **A search button on the bar.** A click opens a small panel that finds the same as
  Start: apps, settings, commands, sums, files, open windows and the web. From there, or
  with a middle click, your browser opens in a small window above the bar; you choose the
  browser the first time the web is needed. The browser keeps the window size you last
  used: the small window is not passed on to the next one. Right-click the button for the
  other browsers and a private window.
- **Two new styles for Alt + Tab**, chosen under Desktop & lock screen by their picture. *Flip 3D*
  is a stack of your live windows in space, *Cover flow* a row with the chosen window in
  the middle, the others turned to the sides and, if you like, reflections on the floor.
  Every window swings from where it really is into its place and back. Typing, Del,
  1 to 9 and the arrow keys work as before; the mouse wheel goes through them, too. The
  grid stays the default.
- **Keyboard on the screen.** A new page under Monitor draws your keys and mouse,
  side buttons included, over games and apps and lights them up as you press them.
  Choose any keys, which stand side by side without holes for the ones left out, their
  look, a size from 50 to 250 percent (one for both, or one each) and a place with
  sliders, together or separately, on one monitor or several, clear of the taskbar. Keys say Ctrl and Alt as on your keyboard, and Caps, Num and
  Scroll lock stay lit while they are on. It is off until you switch it on, nothing
  you press is saved, and you can also switch it from the overlay controls.
- **Voice dot among the keys.** With the keys on screen, a small round sign between
  the Tab row and the mouse shows whether your microphone is open, you are talking,
  muted or deafened in a voice chat call. It needs the widgets, is only there during
  a call, and can be switched off on the Keyboard page or in the Alt+W panel.
- **Overlay on the monitor you want.** Choose one, several or all monitors for the
  statistics, in the Alt+W panel or on the Overlay page, or switch on *Follow the
  mouse* to have them go where the pointer is (the keys on screen have the same
  switch). The Alt+W panel now opens on the monitor the mouse is on.
- **Display colours**: a new page under Monitor that grades each monitor on its
  own: brightness, contrast, gamma (also per channel), temperature, tint,
  shadows, midtones, highlights and black level, plus digital vibrance and hue on
  NVIDIA and AMD graphics. With a before and after preview, presets of your own,
  "Keep these colours?" after a strong change, and Reset back to the original.
- **Notifications come one after another.** On the island for notifications each one drops
  down as a small round icon, opens and says it, while a ring around the icon runs down.
  Then it shrinks to the icon and flies back up, and it is the turn of the next one. A small
  number says how many wait. The pointer on it keeps it there.
- **Colour of the bar**: behind a maximised app the whole bar takes the colour the app
  has right beside it, so both look like one. Or keep the wallpaper, or pick your own
  colour, and choose how much colour there is. Under Widgets > Bar.
- **New private window** in the right-click menu of a browser on the bar and in Start.
- **Utility Uninstaller** (`utility-uninstaller.exe`), next to the installed and the
  portable app and under Settings > About. It brings the Windows taskbar, your lock screen
  picture and your monitor colours back, then deletes the files of the app and nothing
  else. Your settings stay unless you tick a box; then they go to the Recycle Bin. A
  second copy of the app on the same PC is left alone.
- **12-hour or 24-hour time** for every clock of the widgets, now easier to find: beside the
  clock card of the desktop, in Minimal control and under Weather & accounts. The previews
  in the app show it, too.
- **End process tree** in the Task Manager of the widgets, for apps under Processes and for
  every process under Details. It leaves Explorer, the widgets and what Windows needs alone.

### Fixed

- **Alt + Tab sometimes opened the Windows switcher.** Windows hides the keys from the
  widgets while a program that runs as administrator is in front, this app included. Now
  the app hands Alt + Tab, the Windows key and the other shortcuts over to them there, as
  long as it runs as administrator itself. What you type in such a program stays with it.
  It uses a small second process for that, which Task Manager shows. Other programs that
  keep the keys to themselves no longer get in the way for more than some seconds, also
  while you stay in them, and on a busy PC one press never opens both switchers.
- **Flip 3D and Cover flow no longer turn into the grid** because of a single window that
  is closing or has no picture. If they can't be shown once, they are tried again at once
  and the next time, instead of staying off.
- **The levels of wireless devices** on the bar are read again every 90 seconds. Before,
  they could stay old for as long as you used the bar.
- **The widgets came up to a minute and a half after signing in**, and the app said they were
  off until then. Windows starts ordinary programs late when it is busy. Now the app, which
  Windows starts at once, brings them up as soon as there is a desktop.
- **NVIDIA's icon was missing** among the tray icons you can pin. NVIDIA gives it only to
  the first taskbar after you sign in, so the bar now has one that opens the NVIDIA App
  and the NVIDIA Control Panel. The same for AMD Software, should its icon not come.
- **Task Manager** in the search of Start, and in the menu of the Start button, opened that
  of Windows. Now it is the one of the widgets; *Open the original* leads to the other.

## [1.5.5] - 2026-12-28

### Added

- **Minimal and Advanced control for the widgets.** Minimal control has the few big
  choices on one page: a style, theme, colour, size, what is on the bar, where it
  sits, notifications and your town. Advanced control has every option.
- **What's inside**: a page with everything the widgets can do, such as the colour
  picker, night light, cast and all shortcuts, with a search.
- **Reset to default** in both, for the page you are on or for everything, a small
  button beside each changed option that does it for that one, and *Undo last change*.
- The small Widgets card in the sidebar has a switch, so you can turn them on and off
  from any widgets page.
- Any colour of your own as the accent.
- Mute a single app: right-click one of its notifications in the home panel. You find
  it again under Notifications > Muted programs.

### Changed

- **The Widgets section is new from the ground up.** Every option is in one place
  only, on pages ordered by what you see, what opens and how it works. An option that
  has no effect now says why. The search of the app knows all of them.
- **The colour from the wallpaper is one you can see in it.** Bright lines on a dull
  sky count, dark areas no longer turn the colour pale, and soft pictures get a soft
  colour. *Windows* uses the same shade of your accent as Windows itself, on dark and
  on light. The glass keeps the colours of the wallpaper and follows Fit, Stretch,
  Center and Span.
- The preview shows shadow, tint and the glass behind the whole bar.

### Fixed

- **"Automatically hide the taskbar" no longer switches itself on** in Windows while
  the widgets run. It is used only where an empty strip would be left, such as with
  the bar at the top, and stays off once you switch it off. When the widgets end, it is
  checked that Windows has the setting back.
- **With two or more screens**: during a game on one screen the bar on the others can
  be clicked again, a screen that was unplugged or slept gets its bar or taskbar back,
  and the bar returns to its place after waking.
- **Shadows** are soft instead of a dark edge, no longer lie on the widgets next to
  them, don't darken panels that open or close, and also appear at the glass behind the
  whole bar. Switched off, things you drag have none either.
- **No second copy of the app.** With *Always start as administrator* on, opening the
  app while it was running asked for permission again and left another copy waiting.
  The one that runs comes to the front now, without a question.
- The helper that brings the Windows taskbar back is named as such in the Task Manager
  widget, instead of looking like a second copy of the widgets.
- Arrows for moving a widget on the bar are off where they would do nothing, and a list
  of apps that can't be read says so.

## [1.5.4] - 2026-12-27

### Added

- **Choose the screens for the bar** in Widgets > Bar: every connected monitor is
  listed with its number and name, such as *Display 1: EK220Q H3*. A screen you
  switch off keeps the normal Windows taskbar.
- **Task Manager widget**: switch it on in Widgets > Bar. It has the pages of the
  one in Windows: processes, hardware with a graph for the processor, memory, each
  disk, network and graphics card, app history, startup apps, users, details and
  services. There is a search, *Run new task*, and a right-click menu with end task,
  end process tree, efficiency mode, priority, processors, memory dump, file
  location, search online and properties, and a bar at the side for scrolling.
- **Device batteries**: a new widget for the bar shows how full your wireless mouse,
  headset, keyboard and controller are, with a panel for all of them. It knows
  Bluetooth devices, more than 300 mice with their own receiver (ATK, VXE, VGN,
  Redragon, LAMZU, Pulsar, Attack Shark and others), Logitech, Razer, SteelSeries
  Arctis, HyperX Cloud III S, Xbox and PlayStation. Each shows the name of its real
  model, such as ATK U2 Ultimate 2.0, and you can give it a name of your own.
- **The search finds everything in Windows**: all pages and options of the Windows
  settings, the whole control panel (such as "Edit the system environment variables"),
  system tools by their short names (`cmd`, `winver`, `gpedit.msc`) and typed places
  (`%appdata%`). The list scrolls, and your own files come before those of programs.
- **Notification island**: notifications can glide in at the top of the screen. Choose
  its size, its speed, and the main screen, the one you use, or every screen.
- **Shadow** of the bar and the panels: on or off, and from 0 to 150 %.
- **Glass for the apps of Windows**: Paint, Snipping Tool, Photos, Microsoft Store,
  Clock, Edge and the others on your PC each have a switch in Widgets > Look, with
  *All on* and *All off*. The apps themselves work as before.
- **More control over the background of the bar**: glass behind it while an app is
  maximised, while any window is open, always or never, and how strong it is. Also by
  right-clicking the bar.
- **Program updates** in Driver Updater: compares your programs with a list of more
  than 17,000 and updates them with one click. The comparison happens on your PC.
- **Mouse, keyboard and controller software**: recognises devices of Logitech,
  Razer, Corsair, SteelSeries, ATK, MCHOSE, GameSir, 8BitDo and others, and says
  when a newer version is out. Makers that publish no version number are named as
  such, with a link to their page.
- **Far more drivers** in Driver Updater: the scan now also asks Microsoft's catalog
  of signed drivers (Realtek, AMD, Intel, MediaTek and many more), and shows newer
  drivers from NVIDIA, AMD and Intel with a link to the maker.

### Changed

- The widgets are on from the start in a new installation on Windows 11, and a window
  says how to turn them off: the Windows taskbar and everything else is then as
  before. Nothing changes for those who already have the app.
- Windows with glass: on for every app unless you choose otherwise. Games, full-screen
  windows and programs running as administrator stay as they are.
- The app needs much less of the processor and graphics card while it is open: the
  dashboard about a third of what it was. In the tray it paints nothing and gives
  memory back.
- The widgets have a logo of their own: on the Start button of the bar, in the Widgets
  section and on their program.
- Panels of the widgets fly out of their icon and shrink back into it, like windows of
  Windows. The graphics card does all of it.
- Windows with glass are as smooth as without: while one moves, opens, minimises or
  maximises it is a normal window, and the glass comes back softly when it rests. It
  now shows your blurred wallpaper, which costs next to nothing; *Live* is still there
  in Widgets > Look. Windows hidden behind others no longer have any.
- *Springy opening* of other programs' windows is off unless you want it.
- The widgets' bar on the main screen only: the other screens now show the Windows
  taskbar instead of nothing.

## [1.5.3] - 2026-12-27

### Added

- **Tray icons come to the bar by themselves**: new apps in the background show up
  next to the clock. One you switch off stays off. If you have taken the tray icons
  off the bar, switch them on in Widgets > Bar.
- **Make room for all widgets**: when a widget doesn't fit on the bar any more, the
  app asks whether to make everything a little smaller or to leave it off. A bar
  that is too full already can be made to fit with one click. It grows back when
  you switch something off.
- **Which apps** under Every other app lists every app you have opened while the
  app was running, also in the tray, with **Running** or **Closed** and a search.
- **Text on the glass** in Widgets > Look: Easy to read, Balanced or More glass.
- **Undo** after removing a startup entry, and **Back to how it was** in Visual
  effects.

### Changed

- The apps stay exactly in the middle of the screen, however full the bar is.
  When one side has no room left, the widgets at its end move to the other side.
- **Start with Windows** for the widgets is at the top of Widgets > Look, in All
  settings and at the top of the widgets' own settings. It was far down on the
  overview.
- New layout of the bar to start with: disk, memory, clock, apps, processor,
  tray icons, status and AI limits, with **Show desktop** in the corner of the screen. A
  layout you have made stays as it is.
- Glass behind other apps fits the app in front, dark or light, and no longer
  lightens dark ones. The window you use is a little clearer than the others, so
  grey text is easier to read.
- Uninstalling asks whether to **keep** your settings, and keeping them is the
  default. If you say no, they go to the Recycle Bin; before, they were deleted
  for good.
- Settings that have no effect right now say what they need.

### Fixed

- Your settings, the overlay and the layout of the widgets are no longer reset
  when their file is damaged or can't be read for a moment. Whatever makes sense
  in it is kept.
- **Move to Recycle Bin** deleted for good, without a word, on network drives,
  most USB sticks and for files bigger than the bin. Now nothing is deleted, and
  the app says so.
- **Restart as administrator** really restarts the app.
- Any change in Visual effects switched off all menu, tooltip and list effects of
  Windows. Choosing one of them turns them on again. **Enable Peek** works.
- Tweaks that remove an entry from File Explorer can be reverted, also those
  applied with an earlier version. Backups are saved before each change, and are
  never replaced when they can't be read.
- Files with the same content no longer replace each other in quarantine. Files in
  use stay where they are instead of taking up space twice, and restoring never
  replaces a newer file.
- Emptying the Recycle Bin as administrator only touches your own.
- Rolling back a driver works when Windows prefers the newer one. A driver update
  stops if the restore point or the backup you asked for fails.
- The updater of a portable copy without its helper no longer puts the wrong
  program in place of the app.
- After restarting the app, new jobs no longer change old notifications, and Undo
  belongs to the right one.
- Large files & duplicates only removes files that you can see and have ticked.
- The Cleaner no longer says its preview has expired, and shows its result.
- The space analyzer no longer says "This folder is empty" after deleting one
  item, and can be stopped and started again.
- Switches in Settings can be switched back, take effect at once and say when
  something fails. The metrics interval counts right away.
- Driver Updater says when Windows Update couldn't be reached instead of "up to
  date".
- Removing a startup entry asks first and says when it fails.
- Widgets: switching desktops no longer replays the opening animation; windows
  are back to normal after a trial that was ended by force; a settings file that
  can't be read can be replaced with one click; store apps and game launchers can
  be switched off under Every other app; calendar addresses from Apple and GitHub
  profile links are accepted.
- The app uses less processor time and writes less to the drive in the
  background.
- Unreadable colours in the performance and space charts, menus and lists that
  could not be used with the keyboard, and pages that opened scrolled down.

## [1.5.2] - 2026-12-27

### Added

- **Windows with glass** in Widgets > Look: File Explorer, Settings, classic
  right-click menus (Show more options), Notepad, Calculator, Terminal or every
  other app get the blurred glass of the widgets as their background. New windows
  fade in and spring up like the panels of the bar.
  - Below **Every other app** each open app has a switch of its own.
  - Games, full-screen windows and programs running as administrator are left
    alone. Nothing is loaded into any program, and all of them are back to normal
    when you turn this or the widgets off.
  - Windows 11 only. On for File Explorer, Settings and the menus.
- **All settings** of the widgets is a page of the app now, with a search over
  everything: language, font, clock, tint, search engine, notifications, AI
  limits, weather, calendars and more. It works while the widgets are off, too.
- **The search bar finds more**: every option of Driver Updater, its fixes, game
  components and devices, and every option of the widgets and of the app.
  Choosing one opens its page and lights it up.
- **Glass behind the whole bar** in Widgets > Bar: while a window is maximised,
  blurred glass fades in behind the widgets from one side of the screen to the
  other, like the taskbar of Windows. It can also be there always or never.
- **Keep the apps in the middle** in Widgets > Bar: the app icons stay in the
  middle of the screen, and what is beside them grows to the left and right.
- **Start opens** in Widgets > Bar: above the apps, out of the clock pill, or at
  the left, middle or right of the screen.
- The settings window of the widgets has a search as well, and is called Desktop
  Utility. Smooth and fursonek are named under About.
- The widgets are based on [Smooth 0.6.0](https://github.com/fursonek/smooth/releases/tag/v0.6.0)
  now. Thank you, fursonek, and everyone who worked on it! Among what is new:
  - a **Show desktop** button for the bar;
  - Win and Alt+Tab open the widgets in full-screen games too;
  - Win+N opens the notifications, Win+Ctrl+V the volume of each app and Ctrl+Esc
    opens Start;
  - 16 languages, following Windows or chosen in All settings;
  - Alt+Tab shows pictures of minimised windows, and the clipboard list can be
    cleared.

### Changed

- The widgets come back after a restart or shutdown if they were on. Turned off,
  they stay off. **Start with Windows** in Widgets switches this off.
- Start opens above the apps now, wherever they are on the bar, and the bar stays
  in place. It used to grow out of the clock pill.
- The apps are in the middle of the bar. Switch **Keep the apps in the middle** off
  to have the whole row centred as before.

### Fixed

- The Start menu of Windows no longer opens together with the one of the widgets
  on a busy PC or next to games.
- **Shut down**, **Restart** and **Sleep** in the widgets work when the app runs as
  administrator, too; before, nothing happened. Shutting down follows the Fast
  startup setting of Windows, and if Windows refuses, a message says why.
- Windows that are busy when the glass is switched off go back to normal, too.
- The results of the search bar are easier to read in light mode.
- Much more from Smooth 0.6.0: brightness on battery, joining WPA3 networks,
  menus of tray icons, notification sounds, login codes and calendars.

## [1.5.1] - 2026-12-27

### Added

- **Credits** in Settings: thanks to fursonek for
  [Smooth](https://github.com/fursonek/smooth), which the widgets are made of, to
  Raphire for Win11Debloat and to phenomenal911 for the original idea.

### Fixed

- **Vendor drivers** in Driver Updater opens the vendor's page in your browser.
  In the installed app the button did nothing.
- The preview of the widgets has the same accent colour as the widgets on the
  desktop. It was too dark with some wallpapers.

## [1.5.0] - 2026-12-27

### Added

- An **All settings** button in the Widgets sidebar opens every setting of the
  widgets.
- The preview also shows the network and screen time parts of the bar.

### Changed

- The widgets are part of the app now. Their source is in this project and is
  built with it; nothing is downloaded any more. The Smooth that version 1.4.0
  downloaded is removed the first time this version starts, and your widget
  settings, notes and lists are kept.
- Changes to the widgets show on the desktop right away. There is no Apply
  button and the bar no longer restarts.
- Desktop PCs without a battery have no Power tile in quick settings.
- New versions of the widgets come with app updates, not on their own.

## [1.4.0] - 2026-12-26

### Added

- **Widgets**, a third section next to Utility and Driver Updater: a floating
  glass bar with live islands, a home panel, Start and search, quick settings,
  a clipboard list and a window switcher in place of the Windows ones. They are
  the open-source program [Smooth](https://github.com/fursonek/smooth), which
  the app downloads, verifies and controls.
- Try the widgets beside your taskbar first, turn them on or off with one
  click, and choose theme, accent, glass, bar contents and order, home panel
  and keys with a live preview of the real widgets on your own wallpaper.
- The widgets show battery and power saving on laptops and leave the battery
  out on desktop PCs.
- The Windows taskbar comes back when you turn them off, also after a crash,
  and a button brings it back by hand. Made for Windows 11; limited on
  Windows 10.

## [1.3.4] - 2026-12-23

### Added

- With "Start with Windows" and "Always start as administrator" both on, the
  app now starts as administrator at sign-in without a prompt, so the overlay
  can show FPS right away. It is set up the next time the app runs as
  administrator, uses a protected copy in Program Files, and is removed when
  you turn either setting off or uninstall. Installed version only.

## [1.3.3] - 2026-12-23

### Added

- The overlay shows the real frame rate (FPS) of the game or app in front.
  Frames are counted from Windows' own events: nothing is injected into the
  game. Windows requires administrator rights for this, and the Overlay page
  offers a restart when they are missing.
- CPU temperature and CPU power, read from MSI Afterburner while it runs, on
  PCs that don't share them with Windows.

### Changed

- A value that shows N/A now says why on the Overlay page.

## [1.3.2] - 2026-12-21

### Fixed

- Text on Acrylic and Glass now stays readable on any wallpaper. The app
  measures your wallpaper's darkest and brightest parts and how busy it is,
  then sets a denser tint where needed. Cards stay readable even on Vivid,
  and grey secondary text is darker in light mode and brighter in dark mode.

## [1.3.1] - 2026-12-20

### Added

- Debloat: Show changes lists what was applied (with Revert), removed,
  failed, and already set on this PC.
- Services: a Stopped filter, and counts on the Running and Stopped filters.

### Changed

- Checkboxes fill with color instead of showing a tick. Debloat items that
  are already done show a box filled green (active) or purple (removed).
- Bento cards are as tall as their content, and fill the gaps around them.
- Bundled apps that are on this PC are listed first.
- The overlay settings page is laid out as cards.

### Fixed

- Turning the overlay on or opening its controls from the app froze the
  whole program: those commands created windows on the main thread.
- The CPU clock showed the base clock (3600 MHz); it now shows the live
  speed. GPU clocks are read explicitly as the current ones.
- "Always start as administrator" opened the app twice; it now restarts
  elevated before any window appears.
- Console windows flashed open (the power plan watchdog and the wallpaper
  lookup): no command the app runs shows a window any more.
- Services: columns now line up on every row, and stopped services no longer
  show a green dot.

## [1.3.0] - 2026-12-20

### Added

- Performance overlay (Utility > Monitor > Overlay): live GPU and CPU name,
  utilization, temperature, clock and power, GPU fan and video memory, RAM,
  disk and network, drawn over games and apps. Stacked, linear or double
  layout, any position on screen, background opacity, font size and color.
  Press Alt+W anywhere to open its controls, which slide in flush against
  the left edge of the screen and slide back out when closed. Record any
  shortcut you like (Windows' own, like Alt+F4, are refused).
- Debloat shows each item's real state: green when a tweak is in effect
  (even if it was set outside the app), purple when an app was removed, red
  with the reason when the last attempt failed, and greyed out for apps that
  aren't on this PC.

### Changed

- Acrylic and Glass now show your desktop wallpaper, blurred and lined up
  with the screen, under frosted cards (Glass is clearer). Windows 11's own
  acrylic is mostly grey by design, so the app draws the effect itself.

### Fixed

- Settings > About showed version 1.0.1 instead of the installed version.
- Closing an overlay window no longer hides it to the tray.

## [1.2.5] - 2026-12-20

### Added

- Glass window backdrop: frosted, see-through cards over soft color, in light
  and dark mode. It is painted by the app, so it works on every Windows build.

### Changed

- Appearance settings preview right away. Save keeps them; Revert, or leaving
  Settings without saving, puts the old look back.
- Debloat categories have divider lines between options.

### Fixed

- Device tiles with many devices (Chipset & system) squashed their rows into
  thin strips instead of scrolling; they now scroll inside the tile.
- Ring gauges cut off their glow at the ends of the arc.
- Dark mode with Acrylic looked muddy grey: Windows drew light acrylic under
  the dark theme. The window now tells Windows which theme it is in.
- Choosing the saved value again left a pending change behind.

## [1.2.4] - 2026-12-20

### Fixed

- "Check for updates" failed with "GitHub returned 403 Forbidden" once
  GitHub's limit of 60 API requests an hour for your network was used up.
  The check now falls back to github.com's release pages, which have no
  such limit; downloads are still verified against the signed checksums.
  If both fail, the message says when the limit resets.

## [1.2.3] - 2026-12-20

### Added

- Drive health like CrystalDiskInfo: the app reads SMART straight from each
  drive and shows a health percentage (NVMe: 100 minus Percentage Used; SATA
  SSD: the vendor's remaining-life attribute), plus temperature, power-on
  hours, host reads and writes, reallocated, pending and uncorrectable
  sectors. Hard disks get a status from their SMART attributes, never an
  invented percentage, and every missing reading says why.
- Power plans can be removed. Each one is exported to a backup first and can
  be restored from Removed plans; the active plan and Balanced are kept.

### Changed

- Changelog cards open and close when you click anywhere on their header.
- Game components and Driver Updater's All devices are bento grids: one tile
  per group or device category, sized to fit together without gaps.

- Debloat is now a bento grid: each category is a card with its whole list
  (Privacy, System, Appearance and AI on the first row, and so on), and app
  removal has its own section split into Microsoft extras, built-in Windows
  apps, third-party apps and PC maker apps.
- Cleaner is a bento grid too: System junk, Browsers, Graphics & crashes and
  Windows Update & logs side by side, each with its own total.

### Fixed

- Drive health showed "Unknown" for every drive: all WMI storage queries
  failed on a duplicate field, and volumes were never matched to their
  physical drive. The CPU temperature query had the same bug.
- Debloat showed raw identifiers for 92 tweaks and every app
  ("DisableTelemetry", "Microsoft.549981C3F5F10"). Every item now has a
  readable name and a description (that one is Cortana).
- Options that exclude each other, such as how many Edge tabs Alt+Tab shows,
  now let you pick only one.
- The Debloat count no longer mixes tweaks and apps into one number of 275;
  it shows 116 tweaks and 159 removable apps.

- The Utility and Driver Updater buttons in the collapsed sidebar no longer
  squash together, and the narrow rail no longer shows a scrollbar.

## [1.2.2] - 2026-12-20

### Added

- Utility Updater (`utility-updater.exe`), a small separate program that
  ships with the app. "Update now" hands the update to it: it downloads the
  new version with progress, verifies its signature and checksum, installs
  it (setup for installed copies, file replacement that keeps the data
  folder for portable ones) and reopens the app. It can also be run on its
  own from the Start menu ("Update Windows All-in-One Utility").

### Fixed

- Every build can now verify updates: the update public key is built in
  (CI can still override it), so a build without the CI secret no longer
  falls back to "open the release page".

## [1.2.1] - 2026-12-20

### Changed

- The sidebar is now a tree: each group (Monitor, Storage, Clean,
  Optimize, Activity; Driver Updater and Care) is a row with its own icon
  that expands to show its pages on a connecting line. The group with the
  current page opens by itself, and the current page has a soft filled
  highlight.

## [1.2.0] - 2026-12-20

### Added

- Driver Updater, a second mode next to Utility with its own sidebar
  (switch at the top of the sidebar; each mode remembers its last page).
- Driver scan: every device and its driver, checked against
  Microsoft-signed (WHQL) drivers from Windows Update, with Outdated,
  Missing, Problem and Up to date results, category filters and an ignore
  list.
- Driver updates through Windows Update, one at a time or all at once, with
  an optional restore point and an automatic backup of the previous driver.
- Driver history with one-click rollback to the backed-up driver.
- Driver backup and restore for all third-party drivers.
- Game components: detects and installs DirectX, Visual C++ 2005-2022,
  .NET Desktop Runtime, XNA, OpenAL, PhysX and Vulkan through winget.
- Fix tools: no sound, network failure, device errors, invalid (ghost)
  device data, bad resolution, hardware rescan and a driver report.

### Fixed

- The tray icon now shows on the Windows 11 taskbar instead of hiding in
  the overflow menu (only until you choose otherwise in Settings).
- Starting with Windows no longer hangs on the "Starting services" screen:
  startup retries, shows Try again if it still fails, and the
  "Always start as administrator" relaunch is skipped at sign-in, where its
  UAC prompt can't be answered.
- The elevated relaunch keeps its command-line arguments and waits for the
  previous copy to exit.

## [1.1.0] - 2026-12-18

### Added

- "Spatial Glass" redesign: light frosted glass (with a dark mode) over a
  native Windows 11 Mica or Acrylic backdrop, liquid-glass highlights, bento
  grids, seven accent palettes and smooth spring animations throughout.
- Neon glass app icon and branding.
- Notification-area (tray) icon next to the clock: left-click opens the app,
  right-click offers Open, Close to tray and Quit. With Close to tray on
  (default), closing the window keeps the app running in the background;
  with it off, closing quits.
- Bento dashboard with a 0-100 PC health score, the top issues to fix, live
  CPU/GPU gauges, memory, storage, network, quick clean, startup impact,
  debloat status and quick settings.
- Animated, collapsible sidebar with sliding active pill, badges and a
  health mini card; browser-style Back/Forward (Alt+Left/Right, mouse
  buttons).
- Notification center with history and Undo for cleans and tweaks; Windows
  notifications when a job finishes while the app is in the background.
- Space analyzer: list and treemap views, file-type breakdown, largest
  files, and a Windows 11-style right-click menu (Open, Open in Terminal,
  Copy path, Rename, Properties, Recycle Bin, Show more options for the
  native Explorer menu).
- Large & duplicate files: byte-identical duplicate finder (size, then
  partial and full BLAKE3 hashes) with safe bulk recycling.
- 13 new cleaner categories: thumbnail cache, Chrome, Edge, Brave, Opera and
  Firefox caches, GPU shader caches, crash dumps, Windows Update downloads,
  Delivery Optimization, servicing logs, app caches and developer caches,
  with warnings when an owning app is running.
- Quarantine page to search, restore or permanently delete cleaned files.
- Debloat presets (Light, Balanced, Aggressive), Windows services and
  scheduled tasks as reversible tweaks, more privacy tweaks (Widgets,
  advertising ID, Edge startup boost, web search) and an optional System
  Restore point before applying.
- Processes page (grouped by app, CPU, memory, disk, End task, priority) and
  Services page (start, stop, start type with exact revert).
- Per-core CPU and disk read/write activity on the Performance page.
- Update prompt on launch with Download and install, Skip for now and Skip
  this version; installed copies update through the setup wizard, portable
  copies replace their own exe.
- Per-user setup wizard with Launch, desktop shortcut and Start with Windows
  options on the finish page, and a portable zip that keeps all data in its
  own folder.
- Changelog timeline built from CHANGELOG.md at build time, with collapsible
  New / Improved / Fixed / Removed cards and a "What's new" dialog after an
  update.

### Changed

- Clean, debloat, update and analysis work runs on background threads, so
  the window never freezes.
- Appearance settings: color mode, window backdrop, glass intensity, motion
  level and accent.
- Start with Windows now really registers the app at sign-in (and can start
  minimized).
- The Beta update channel also offers newer stable releases.
- Expired quarantine entries are deleted automatically after 30 days.

### Fixed

- Repeated cleaner previews no longer pile up in memory.
- Caption text contrast meets WCAG AA in light and dark mode.

### Removed

- The dark green "mythos" theme and the starfield background.

## [1.0.1] - 2026-12-15

### Added

- Global search palette (`Ctrl+K`) across pages, debloat tweaks, startup apps
  and disks, with breadcrumb locations and keyboard navigation.
- Disk health details: SMART counters (temperature, wear, power-on hours,
  read/write errors, failure prediction) on the Disks page.
- Disk space explorer: parallel recursive scanner, sortable tree, treemap,
  scan progress/cancel and delete-to-Recycle-Bin.
- Full Win11Debloat catalog (92 registry features, 12 categories) plus 159
  bundled Store apps, with multi-value plans, exact raw-value backups, whole-key
  deletion support and per-item revert.
- Startup manager with Task Manager-style controls: enable/disable via
  StartupApproved flags, delete, add and reveal entries.
- Visual effects page bound to the live Windows "Performance Options" values.
- Power plan selection with an "always keep active" watchdog and the hidden
  Ultimate Performance plan.
- "Always start as administrator" and a restart-elevated action.
- In-app changelog with release timeline cards.
- Mythos-inspired design system: green-tinted dark palette, starfield, glass
  cards, mint accent with glow, light display headings, stylized checkboxes,
  callouts and inline code chips.

### Changed

- The desktop shell is Tauri 2 + React again (the short-lived GPUI shell was
  removed); the frontend lives in `frontend/` with a Tailwind 4 design system.
- Cleaner: batch "Clean selected" now plans and executes every selected
  category instead of only previewing, and the Recycle Bin target reports the
  freed space with a direct-delete fallback.
- Cleaner: quarantine can be emptied instantly.
- Audit log details carry the cleaned target and human-readable sizes.

### Fixed

- Release builds now enable `custom-protocol`, so the shipped exe serves the
  embedded frontend instead of pointing at `localhost:5173`.
- Sidebar expand/collapse animates again (reduced-motion no longer kills all
  transitions).
- Settings switches no longer overflow their rows.
- CPU temperature falls back to thermal performance counters when the ACPI
  zone is missing.

## [0.1.0] - 2026-12-14

- Initial repository setup.

