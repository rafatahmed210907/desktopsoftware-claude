// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Starting, stopping and configuring the widgets.
//!
//! Everything goes through the program's own command line (`--try`, `--quit`,
//! `--reload`, `--restore`). It is always started with the user's ordinary
//! rights: its file is one any program of the user can change, so it must
//! never run as administrator.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use core_system::StartupManager;
use core_system::package;
use core_system::user_process::{self, UserProcess};
use serde::Serialize;
use serde_json::{Map, Value as Json};

use crate::preview::{self, Rendering};
use crate::{Support, WidgetError, options, support};

/// Name of the startup entry, the same one the widgets' own settings use.
const STARTUP_NAME: &str = "Smooth";
/// Tells the program that Windows starts it: it leaves again if [`OFF_NOTE`]
/// is there.
const SIGN_IN: &str = "--signin";
/// In the data folder while the user has the widgets turned off. The program
/// removes it when it starts in place of the taskbar.
const OFF_NOTE: &str = "turned-off.txt";
/// There once the startup entry was set up. If the entry is gone after that,
/// somebody has removed it, and it is not made again unasked. `--forget`
/// removes it as well.
const SET_UP_NOTE: &str = "starts-with-windows.txt";
/// The accent of Windows as it is installed.
const DEFAULT_ACCENT: &str = "#0078d4";

/// How long signing in may take until there is a taskbar.
const DESKTOP_TIME: Duration = Duration::from_secs(120);
const START_TIME: Duration = Duration::from_secs(12);
/// It gives Explorer two seconds to bring the taskbar back.
const QUIT_TIME: Duration = Duration::from_secs(12);
const TASKBAR_TIME: Duration = Duration::from_secs(4);
/// The running program saves its settings 0.4 seconds after a change.
const SAVE_TIME: Duration = Duration::from_millis(700);

/// How the widgets are started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Beside the Windows taskbar; hides nothing and takes no keys.
    Trial,
    /// In place of the taskbar, as set in the settings.
    Full,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub support: Support,
    pub windows_build: Option<u32>,
    /// A laptop or tablet: battery and power saving matter there.
    pub has_battery: bool,
    /// The program is there. False only for an incomplete copy of the app.
    pub available: bool,
    pub smooth_version: &'static str,
    pub running: bool,
    /// Running beside the taskbar.
    pub trial: bool,
    /// The transparency effects of Windows are on; without them nothing has glass.
    pub transparency: bool,
    /// The Windows taskbar is hidden.
    pub taskbar_hidden: bool,
    pub start_with_windows: bool,
    /// Pinned to the bar; they need room there.
    pub tray_icons: usize,
    /// Who chooses the picture of the lock screen.
    pub lock_screen: crate::lock::Source,
    /// The connected screens, the main one first.
    pub screens: Vec<crate::screens::Screen>,
    pub options: Option<Map<String, Json>>,
    /// Why the settings can't be shown.
    pub options_error: Option<String>,
}

/// The widgets on this PC, for the signed-in user.
#[derive(Debug, Clone)]
pub struct Desktop {
    pub(crate) program: PathBuf,
    /// Settings, notes and lists. The original Smooth uses the same folder,
    /// so whoever had it finds everything again.
    pub(crate) data: PathBuf,
    /// Where version 1.4.0 of the app installed the downloaded original.
    downloaded: PathBuf,
}

impl Desktop {
    pub fn new(program: PathBuf) -> Result<Self, WidgetError> {
        let own = if core_model::STORE {
            package::folder()
        } else {
            None
        };
        let local = own
            .or_else(imp::local_app_data)
            .ok_or_else(|| desktop_error("couldn't find your AppData folder"))?;
        Ok(Self {
            program,
            data: local.join("Smooth"),
            downloaded: local.join(r"Programs\Smooth"),
        })
    }

    pub(crate) fn settings_file(&self) -> PathBuf {
        self.data.join("config.toml")
    }

    /// After how many seconds without a key or the mouse nobody is there.
    pub fn idle_after(&self) -> u32 {
        let saved = options::read(&self.settings_file()).ok();
        let seconds = saved.and_then(|all| all.get("desktopIconsAfter")?.as_u64());
        seconds.map_or(30, |seconds| seconds as u32)
    }

    /// Whether only a key or a click ends that, not a mouse that was moved.
    pub fn wakes_by_click(&self) -> bool {
        let saved = options::read(&self.settings_file()).ok();
        saved.is_some_and(|all| all.get("idleWakeClick").and_then(|on| on.as_bool()) == Some(true))
    }

    /// The keys of the connected screens that stay as they are meanwhile. As
    /// in the widgets one of them goes idle in any case, the main one.
    pub fn idle_screens_off(&self) -> Vec<String> {
        let saved = options::read(&self.settings_file()).ok();
        let off: Vec<String> = saved
            .and_then(|all| serde_json::from_value(all.get("idleScreensOff")?.clone()).ok())
            .unwrap_or_default();
        if off.is_empty() {
            return off;
        }
        let here: Vec<String> = crate::screens::list().into_iter().map(|s| s.key).collect();
        awake_of(&here, &off)
    }

    /// The process that runs now and how it was started, if any.
    fn running(&self) -> Option<(u32, Mode)> {
        imp::running(&self.data)
    }

    /// Lets the widgets' shortcuts work over programs that run as
    /// administrator, for as long as the app runs. See [`crate::keys`].
    pub fn hand_over_keys(&self) {
        crate::keys::start(self.program.clone(), self.data.clone());
    }

    /// In the process that does this, see [`crate::keys::SWITCH`]. Returns its
    /// exit code once nobody needs it any more.
    pub fn help_with_keys(self) -> i32 {
        crate::keys::help(self.program, self.data)
    }

    /// Whether `pid` runs the program of this app, and not an older copy.
    fn is_current(&self, pid: u32) -> bool {
        imp::program_of(pid).is_some_and(|path| same(&path, &self.program))
    }

    /// It writes this file before it hides the taskbar and deletes it once the
    /// taskbar is back.
    fn taskbar_hidden(&self) -> bool {
        self.data.join("taskbar.txt").exists()
    }

    pub fn status(&self) -> Status {
        let running = self.running();
        let (options, options_error) = match options::read(&self.settings_file()) {
            Ok(options) => (Some(options), None),
            Err(error) => (None, Some(error.to_string())),
        };
        Status {
            support: support(),
            windows_build: core_system::os::windows_build(),
            has_battery: core_system::os::has_battery(),
            available: self.program.is_file(),
            smooth_version: crate::SMOOTH_VERSION,
            running: running.is_some(),
            trial: running.is_some_and(|(_, mode)| mode == Mode::Trial),
            transparency: core_system::os::transparency(),
            taskbar_hidden: self.taskbar_hidden(),
            start_with_windows: entry() == Some(true),
            tray_icons: options::tray_icons(&self.settings_file()),
            lock_screen: crate::lock::source(),
            screens: crate::screens::list(),
            options,
            options_error,
        }
    }

    /// The widgets as pictures, painted into `folder`. `accent` is `#rrggbb`,
    /// or `windows` for the accent colour of Windows.
    pub fn render(
        &self,
        folder: &Path,
        dark: bool,
        accent: &str,
        clock: &str,
    ) -> Result<Rendering, WidgetError> {
        self.check()?;
        let windows;
        let accent = if accent == "windows" {
            windows =
                core_system::os::accent_colour(dark).unwrap_or_else(|| DEFAULT_ACCENT.to_owned());
            &windows
        } else {
            accent
        };
        let look = preview::Look {
            dark,
            accent,
            battery: core_system::os::has_battery(),
            clock,
        };
        preview::render(&self.program, folder, look)
    }

    /// Single cards of the desktop as they are, painted into `folder`.
    /// Whatever is in it goes afterwards: the texts belong to the user.
    pub fn render_cards(
        &self,
        folder: &Path,
        dark: bool,
        accent: &str,
        clock: &str,
        cards: &[Json],
    ) -> Result<Rendering, WidgetError> {
        self.check()?;
        let accent = if accent == "windows" {
            core_system::os::accent_colour(dark).unwrap_or_else(|| DEFAULT_ACCENT.to_owned())
        } else {
            accent.to_owned()
        };
        let look = preview::Look {
            dark,
            accent: &accent,
            battery: core_system::os::has_battery(),
            clock,
        };
        let drawn = preview::render_cards(&self.program, folder, look, cards);
        let _ = std::fs::remove_dir_all(folder);
        drawn
    }

    fn check(&self) -> Result<(), WidgetError> {
        if support() == Support::None {
            return Err(desktop_error(
                "this version of Windows can't run the widgets",
            ));
        }
        if !self.program.is_file() {
            return Err(desktop_error(format!(
                "{} is missing; install the app again",
                crate::PROGRAM
            )));
        }
        Ok(())
    }

    /// Starts them, replacing an older copy or one in the other mode.
    pub fn start(&self, mode: Mode) -> Result<(), WidgetError> {
        self.check()?;
        if let Some((pid, now)) = self.running() {
            if now == mode && self.is_current(pid) {
                return Ok(());
            }
            // In place of the taskbar again: it need not come back in between.
            if now == Mode::Full && mode == Mode::Full {
                self.stop_for_next()?;
            } else {
                self.stop()?;
            }
        }
        // The app has asked and shown everything the first-run window would.
        let settings = self.settings_file();
        if options::skip_welcome(&settings).is_err() {
            // It makes no sense to anyone. It is kept, and there is a new one.
            options::set_aside(&settings)?;
            options::skip_welcome(&settings)?;
        }
        let switches: &[&str] = match mode {
            Mode::Trial => &["--try"],
            Mode::Full => &[],
        };
        let started = self.run(switches)?;
        self.wait_for_start(&started, START_TIME)
    }

    /// The user turns them on. In place of the taskbar they also come back at
    /// the next sign-in, unless "Start with Windows" was switched off.
    pub fn turn_on(&self, mode: Mode) -> Result<(), WidgetError> {
        self.start(mode)?;
        match mode {
            Mode::Full => {
                self.note_off(false)?;
                self.come_back()
            }
            Mode::Trial => self.note_off(true),
        }
    }

    /// Has the user ever had widgets here, or decided about them?
    fn is_new(&self) -> bool {
        let traces = [
            self.settings_file(),
            self.data.join(OFF_NOTE),
            self.data.join(SET_UP_NOTE),
        ];
        !traces.iter().any(|path| path.exists())
    }

    /// Whether they could be turned on here, and nobody has decided yet.
    pub fn is_first(&self) -> bool {
        support() == Support::Full
            && self.program.is_file()
            && self.running().is_none()
            && self.is_new()
    }

    /// For the first start of a new installation: they are on unless the user
    /// decides otherwise. Only where they work fully. False: nothing was done.
    pub fn turn_on_first(&self) -> Result<bool, WidgetError> {
        if !self.is_first() {
            return Ok(false);
        }
        self.turn_on(Mode::Full).map(|()| true)
    }

    /// The user turns them off, and they stay off after a restart.
    pub fn turn_off(&self) -> Result<(), WidgetError> {
        self.note_off(true)?;
        self.stop()
    }

    fn note_off(&self, off: bool) -> Result<(), WidgetError> {
        let note = self.data.join(OFF_NOTE);
        let result = if off {
            std::fs::create_dir_all(&self.data).and_then(|()| std::fs::write(&note, ""))
        } else {
            std::fs::remove_file(&note)
        };
        match result {
            Err(error) if off || error.kind() != std::io::ErrorKind::NotFound => {
                Err(desktop_error(format!(
                    "couldn't remember whether the widgets are on: {error}"
                )))
            }
            _ => Ok(()),
        }
    }

    /// Has Windows start them at sign-in, unless the user said no to that.
    fn come_back(&self) -> Result<(), WidgetError> {
        let removed = self.data.join(SET_UP_NOTE).exists();
        match entry() {
            Some(false) => Ok(()),
            None if removed => Ok(()),
            _ => self.set_start_with_windows(true),
        }
    }

    /// Entries from before 1.5.2 start the widgets whether they were on or not.
    fn update_entry(&self) -> Result<(), WidgetError> {
        if core_model::STORE {
            return Ok(());
        }
        let startup = StartupManager::new();
        let old = format!("\"{}\"", self.program.display());
        match startup.user_entry_command(STARTUP_NAME) {
            Some(command) if command.trim().eq_ignore_ascii_case(&old) => startup
                .set_user_entry_command(STARTUP_NAME, &self.at_sign_in())
                .map_err(|error| desktop_error(error.to_string())),
            _ => Ok(()),
        }
    }

    /// What Windows runs at sign-in.
    fn at_sign_in(&self) -> String {
        format!("\"{}\" {SIGN_IN}", self.program.display())
    }

    /// At every start of the app: widgets that were turned on before they
    /// could come back by themselves do so from now on. True when that is new.
    pub fn keep_on(&self) -> Result<bool, WidgetError> {
        self.update_entry()?;
        let on = self
            .running()
            .is_some_and(|(pid, mode)| mode == Mode::Full && self.is_current(pid));
        if !on || entry().is_some() {
            return Ok(false);
        }
        self.come_back()?;
        Ok(entry().is_some())
    }

    /// Whether they are to be there after signing in: they were on, and
    /// "Start with Windows" is, here and in Task Manager.
    fn comes_back(&self, entry: Option<bool>) -> bool {
        entry == Some(true) && self.program.is_file() && !self.data.join(OFF_NOTE).exists()
    }

    /// Windows has started the app at sign-in. It gets to the ordinary startup
    /// entries only later, on a busy PC more than a minute later, so the
    /// widgets are started from here as soon as there is a desktop. The entry
    /// stays; the program does nothing when it is there already.
    pub fn come_up(&self) -> Result<bool, WidgetError> {
        let wanted = || self.comes_back(entry());
        if !wanted() || support() == Support::None {
            return Ok(false);
        }
        let ready = wait_until(DESKTOP_TIME, || {
            self.running().is_some() || imp::has_taskbar()
        });
        // It may have taken a while, and they may be off or on by now.
        if !ready || self.running().is_some() || !wanted() {
            return Ok(false);
        }
        let started = self.run(&[SIGN_IN])?;
        // The startup entry was faster by a moment.
        if started.wait(0).is_some() && self.running().is_some() {
            return Ok(false);
        }
        self.wait_for_start(&started, DESKTOP_TIME).map(|()| true)
    }

    fn wait_for_start(&self, started: &UserProcess, time: Duration) -> Result<(), WidgetError> {
        let since = Instant::now();
        loop {
            if let Some((pid, _)) = self.running() {
                if user_process::unexpectedly_elevated(pid) {
                    let _ = self.stop();
                    return Err(desktop_error(
                        "the widgets started with administrator rights, which isn't safe, so they were closed again",
                    ));
                }
                return Ok(());
            }
            if started.wait(0).is_some() {
                return Err(desktop_error(
                    "the widgets closed again right after starting",
                ));
            }
            if since.elapsed() > time {
                return Err(desktop_error("the widgets didn't start in time"));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Ends them and makes sure the Windows taskbar is back.
    pub fn stop(&self) -> Result<(), WidgetError> {
        if self.running().is_some() {
            self.run(&["--quit"])?.wait(millis(QUIT_TIME));
            if !wait_until(QUIT_TIME, || self.running().is_none()) {
                return Err(desktop_error(
                    "the widgets don't answer; end them in Task Manager",
                ));
            }
        }
        // They and their guard both put the taskbar back; this is the third net.
        if self.taskbar_hidden() && !wait_until(TASKBAR_TIME, || !self.taskbar_hidden()) {
            self.run(&["--restore"])?.wait(millis(QUIT_TIME));
            if self.taskbar_hidden() {
                return Err(desktop_error(
                    "the Windows taskbar didn't come back yet; restart Windows Explorer in Task Manager",
                ));
            }
        }
        Ok(())
    }

    /// Ends them because others follow at once. If those don't come, the guard
    /// of the ones that ended brings the taskbar back after half a minute.
    fn stop_for_next(&self) -> Result<(), WidgetError> {
        self.run(&["--quit", "next"])?.wait(millis(QUIT_TIME));
        if wait_until(QUIT_TIME, || self.running().is_none()) {
            return Ok(());
        }
        self.stop()
    }

    fn run(&self, switches: &[&str]) -> Result<UserProcess, WidgetError> {
        user_process::spawn(&self.program, switches)
            .map_err(|error| desktop_error(format!("couldn't start the widgets: {error}")))
    }

    /// Opens the settings window of the running widgets.
    pub fn open_settings(&self) -> Result<(), WidgetError> {
        if self.running().is_none() {
            return Err(desktop_error("turn the widgets on first"));
        }
        self.run(&[]).map(drop)
    }

    /// The user moves the cards on the desktop itself.
    pub fn arrange(&self) -> Result<(), WidgetError> {
        match self.running() {
            Some((pid, _)) if self.is_current(pid) => self.run(&["--arrange"]).map(drop),
            _ => Err(desktop_error("turn the widgets on first")),
        }
    }

    /// Whether the widgets can tell how far the downloads of this browser are.
    pub fn follows(&self, program: &str) -> Result<bool, WidgetError> {
        Ok(self.run(&["--reads", program])?.wait(millis(START_TIME)) == Some(0))
    }

    /// Shows a sample in the motion island for a few seconds, also while that is off.
    pub fn try_island(&self, what: &str) -> Result<(), WidgetError> {
        if !matches!(what, "call" | "music" | "download" | "message") {
            return Err(desktop_error("there is no such sample"));
        }
        match self.running() {
            Some((pid, _)) if self.is_current(pid) => self.run(&["--notch-test", what]).map(drop),
            _ => Err(desktop_error("turn the widgets on first")),
        }
    }

    /// Sets a settings file that can't be read aside and starts with a new one.
    pub fn repair(&self) -> Result<(), WidgetError> {
        let file = self.settings_file();
        if options::read(&file).is_ok() {
            return Ok(());
        }
        let mode = self.running().map(|(_, mode)| mode);
        self.stop()?;
        options::set_aside(&file)?;
        options::skip_welcome(&file)?;
        mode.map_or(Ok(()), |mode| self.start(mode))
    }

    /// Changes settings. Running widgets take them over at once.
    pub fn configure(&self, patch: &Map<String, Json>) -> Result<(), WidgetError> {
        let file = self.settings_file();
        self.take_over(
            || options::write(&file, patch),
            || {
                let now = options::read(&file)?;
                Ok(patch
                    .iter()
                    .all(|(name, value)| options::same(now.get(name), value)))
            },
        )
    }

    /// Writes the settings file and lets running widgets read it. `taken`:
    /// whether the change is still there after that.
    pub(crate) fn take_over(
        &self,
        write: impl Fn() -> Result<(), WidgetError>,
        taken: impl Fn() -> Result<bool, WidgetError>,
    ) -> Result<(), WidgetError> {
        let Some((pid, mode)) = self.running() else {
            return write();
        };
        if !self.is_current(pid) {
            // An older copy can't reload, and saves its own settings on the way out.
            self.stop()?;
            let written = write();
            self.start(mode)?;
            return written;
        }
        // Something just changed in its own settings window may be saved over
        // ours; then once more is enough.
        for _ in 0..2 {
            write()?;
            if self.run(&["--reload"])?.wait(millis(START_TIME)) != Some(0) {
                return Err(desktop_error("the widgets don't answer"));
            }
            std::thread::sleep(SAVE_TIME);
            if taken()? {
                return Ok(());
            }
        }
        Err(desktop_error("the widgets didn't take over the change"))
    }

    /// Whether Windows starts them at sign-in, if they were on. Turning it off keeps the entry
    /// and only marks it disabled, as Task Manager does.
    pub fn set_start_with_windows(&self, on: bool) -> Result<(), WidgetError> {
        let result = if on {
            self.check()?;
            // They come back if they were on. Without the note they would come
            // up at the next sign-in although nobody has turned them on yet.
            if !self.running().is_some_and(|(_, mode)| mode == Mode::Full) {
                self.note_off(true)?;
            }
            let _ = std::fs::create_dir_all(&self.data)
                .and_then(|()| std::fs::write(self.data.join(SET_UP_NOTE), ""));
            if core_model::STORE {
                package::set_starts(package::WIDGETS, true)
            } else {
                StartupManager::new()
                    .add(STARTUP_NAME, &self.at_sign_in())
                    .map(drop)
                    .map_err(|error| error.to_string())
            }
        } else if entry().is_none() {
            Ok(())
        } else if core_model::STORE {
            package::set_starts(package::WIDGETS, false)
        } else {
            StartupManager::new()
                .set_enabled(&format!("hkcu-run:{STARTUP_NAME}"), false)
                .map_err(|error| error.to_string())
        };
        result.map_err(desktop_error)
    }

    /// At every start of the app: running widgets of an older version are
    /// replaced by those of this one, in the same mode.
    pub fn bring_up_to_date(&self) -> Result<bool, WidgetError> {
        match self.running() {
            Some((pid, mode)) if !self.is_current(pid) => {
                // Only copies that belong to the app, not one somebody runs on their own.
                let ours = imp::program_of(pid).is_some_and(|path| {
                    path.parent() == self.program.parent() || path.starts_with(&self.downloaded)
                });
                if !ours {
                    return Ok(false);
                }
                self.start(mode).map(|()| true)
            }
            _ => Ok(false),
        }
    }

    /// Version 1.4.0 downloaded the original Smooth and installed it. Removes
    /// that copy and carries on with the built-in one; settings, notes and
    /// lists stay. `cache` is the folder the download was kept in, and the
    /// sign that the app did it. True when there was something to remove.
    pub fn replace_downloaded(&self, cache: &Path) -> Result<bool, WidgetError> {
        if core_model::STORE || !cache.join("smooth-0.5.0.exe").is_file() {
            return Ok(false);
        }
        self.check()?;
        let failed = |error: std::io::Error| {
            desktop_error(format!("couldn't remove the downloaded Smooth: {error}"))
        };
        // The original doesn't say how it runs, but a trial ran from the download.
        let mode = self.running().map(|(pid, mode)| {
            let trial = imp::program_of(pid).is_some_and(|path| path.starts_with(cache));
            if trial { Mode::Trial } else { mode }
        });
        self.stop()?;

        let at_sign_in = StartupManager::new().user_entry_enabled(STARTUP_NAME);
        if self.downloaded.join("smooth.exe").is_file() {
            // Its guard process ends a few seconds after it and holds the file.
            for name in ["smooth.exe", "smooth.old.exe", "smooth.new.exe"] {
                let file = self.downloaded.join(name);
                if !wait_until(QUIT_TIME, || {
                    !file.exists() || std::fs::remove_file(&file).is_ok()
                }) {
                    std::fs::remove_file(&file).map_err(failed)?;
                }
            }
            // Goes only when nothing else is in it.
            let _ = std::fs::remove_dir(&self.downloaded);
            imp::forget_installation();
        }
        if at_sign_in.is_some() {
            self.set_start_with_windows(true)?;
            if at_sign_in == Some(false) {
                self.set_start_with_windows(false)?;
            }
        }
        std::fs::remove_dir_all(cache).map_err(failed)?;
        if let Some(mode) = mode {
            self.start(mode)?;
        }
        Ok(true)
    }
}

/// Those of the connected screens, the main one first, that are in `off`: not
/// all of them.
fn awake_of(here: &[String], off: &[String]) -> Vec<String> {
    let awake: Vec<String> = here.iter().filter(|k| off.contains(k)).cloned().collect();
    let all = awake.len() == here.len();
    awake.into_iter().skip(usize::from(all)).collect()
}

/// Whether Windows starts them at sign-in. `None`: there is no entry, or in the
/// edition of the Microsoft Store nobody has said no to it.
fn entry() -> Option<bool> {
    if core_model::STORE {
        package::starts(package::WIDGETS)
    } else {
        StartupManager::new().user_entry_enabled(STARTUP_NAME)
    }
}

fn desktop_error(text: impl Into<String>) -> WidgetError {
    WidgetError::Desktop(text.into())
}

/// Whether both are the same file, however the path is written.
pub(crate) fn same(a: &Path, b: &Path) -> bool {
    if let (Ok(a), Ok(b)) = (a.canonicalize(), b.canonicalize()) {
        return a == b;
    }
    a.to_string_lossy()
        .eq_ignore_ascii_case(&b.to_string_lossy())
}

fn millis(time: Duration) -> u32 {
    time.as_millis() as u32
}

pub(crate) fn wait_until(time: Duration, done: impl Fn() -> bool) -> bool {
    let since = Instant::now();
    while !done() {
        if since.elapsed() > time {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

/// The file of a running program.
pub(crate) fn program_of(pid: u32) -> Option<PathBuf> {
    imp::program_of(pid)
}

#[cfg(windows)]
mod imp {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};

    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_LocalAppData, FOLDERID_Programs, SHGetKnownFolderPath,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GWLP_USERDATA, GetShellWindow, GetWindowLongPtrW, GetWindowThreadProcessId,
    };
    use windows_sys::core::GUID;

    use super::Mode;

    /// Asked of Windows, not of an environment variable.
    fn known_folder(id: &GUID) -> Option<PathBuf> {
        unsafe {
            let mut text = std::ptr::null_mut();
            let result = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut text);
            let path = (result >= 0 && !text.is_null()).then(|| {
                let length = (0..).take_while(|&at| *text.add(at) != 0).count();
                std::ffi::OsString::from_wide(std::slice::from_raw_parts(text, length)).into()
            });
            CoTaskMemFree(text.cast_const().cast());
            path
        }
    }

    pub fn local_app_data() -> Option<PathBuf> {
        known_folder(&FOLDERID_LocalAppData)
    }

    /// The Start menu shortcut and the entry in Installed apps that the
    /// downloaded original made for itself.
    pub fn forget_installation() {
        if let Some(programs) = known_folder(&FOLDERID_Programs) {
            let _ = std::fs::remove_file(programs.join("Smooth.lnk"));
        }
        let _ = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .delete_subkey_all(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Smooth");
    }

    /// Whether Explorer has come so far that there is a desktop and a taskbar.
    pub fn has_taskbar() -> bool {
        let class: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
        unsafe {
            !GetShellWindow().is_null() && !FindWindowW(class.as_ptr(), std::ptr::null()).is_null()
        }
    }

    /// The program has one hidden window, titled with its data folder. Its
    /// user data is 1 for a trial.
    pub fn running(data: &Path) -> Option<(u32, Mode)> {
        let class: Vec<u16> = "SmoothShellHost\0".encode_utf16().collect();
        let title: Vec<u16> = data.as_os_str().encode_wide().chain([0]).collect();
        let mut pid = 0;
        unsafe {
            let window = FindWindowW(class.as_ptr(), title.as_ptr());
            if window.is_null() {
                return None;
            }
            GetWindowThreadProcessId(window, &mut pid);
            let mode = if GetWindowLongPtrW(window, GWLP_USERDATA) == 1 {
                Mode::Trial
            } else {
                Mode::Full
            };
            (pid != 0).then_some((pid, mode))
        }
    }

    pub fn program_of(pid: u32) -> Option<PathBuf> {
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let mut buffer = [0u16; 1024];
            let mut length = buffer.len() as u32;
            let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length);
            CloseHandle(process);
            (ok != 0).then(|| std::ffi::OsString::from_wide(&buffer[..length as usize]).into())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::{Path, PathBuf};

    use super::Mode;

    pub fn local_app_data() -> Option<PathBuf> {
        None
    }
    pub fn forget_installation() {}
    pub fn has_taskbar() -> bool {
        false
    }
    pub fn running(_data: &Path) -> Option<(u32, Mode)> {
        None
    }
    pub fn program_of(_pid: u32) -> Option<PathBuf> {
        None
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Nothing is there or running in an empty folder.
    fn empty(name: &str) -> Desktop {
        let folder =
            std::env::temp_dir().join(format!("aio-desktop-{name}-{}", std::process::id()));
        Desktop {
            program: folder.join("utility-widgets.exe"),
            downloaded: folder.join("Programs"),
            data: folder,
        }
    }

    #[test]
    fn one_screen_goes_idle_in_any_case() {
        let k = |all: &[&str]| all.iter().map(ToString::to_string).collect::<Vec<_>>();
        let here = k(&["A", "B"]);
        assert_eq!(awake_of(&here, &k(&["B", "Z"])), ["B"]);
        assert_eq!(awake_of(&here, &k(&["B", "A"])), ["B"], "not the main one");
        assert!(awake_of(&here[..1], &k(&["A"])).is_empty());
        assert!(awake_of(&[], &k(&["A"])).is_empty());
    }

    #[test]
    fn reports_a_pc_where_nothing_runs() {
        let status = empty("status").status();
        assert!(!status.available && !status.running && !status.trial && !status.taskbar_hidden);
        assert_eq!(status.options.unwrap()["replaceTaskbar"], true);
    }

    #[test]
    fn a_missing_program_is_an_error_that_says_what_to_do() {
        let desktop = empty("missing");
        let error = desktop.start(Mode::Full).unwrap_err().to_string();
        assert!(error.contains("install the app again"), "{error}");
        assert!(desktop.set_start_with_windows(true).is_err());
        assert!(desktop.open_settings().is_err());
        assert!(desktop.stop().is_ok(), "nothing to stop");
        assert!(!desktop.bring_up_to_date().unwrap());
        assert!(!desktop.keep_on().unwrap(), "nothing runs");
        assert!(desktop.turn_on(Mode::Full).is_err());
    }

    #[test]
    fn a_settings_file_that_makes_no_sense_is_kept_and_replaced() {
        let desktop = empty("repair");
        std::fs::create_dir_all(&desktop.data).unwrap();
        std::fs::write(desktop.settings_file(), "[bar\norder").unwrap();
        assert!(desktop.status().options_error.is_some());
        desktop.repair().unwrap();
        let status = desktop.status();
        assert!(status.options_error.is_none() && status.options.is_some());
        let kept = std::fs::read(desktop.data.join("config.broken.toml")).unwrap();
        assert_eq!(kept, b"[bar\norder");
        desktop.repair().unwrap();
        // Another one doesn't take its place.
        std::fs::write(desktop.settings_file(), "[look\n").unwrap();
        desktop.repair().unwrap();
        let read = |name: &str| std::fs::read(desktop.data.join(name)).unwrap();
        assert_eq!(read("config.broken.toml"), b"[bar\norder");
        assert_eq!(read("config.broken-2.toml"), b"[look\n");
        std::fs::remove_dir_all(&desktop.data).unwrap();
    }

    #[test]
    fn only_somebody_new_gets_them_unasked() {
        let desktop = empty("new");
        assert!(desktop.is_new());
        assert!(!desktop.turn_on_first().unwrap(), "there is no program");
        assert!(!desktop.data.exists(), "and nothing was written");
        desktop.note_off(true).unwrap();
        assert!(!desktop.is_new(), "who turned them off is not asked again");
        desktop.note_off(false).unwrap();
        assert!(desktop.is_new());
        std::fs::write(desktop.settings_file(), "").unwrap();
        assert!(!desktop.is_new(), "had them before");
        std::fs::remove_dir_all(&desktop.data).unwrap();
    }

    #[test]
    fn remembers_that_they_were_turned_off() {
        let desktop = empty("off");
        let note = desktop.data.join(OFF_NOTE);
        assert!(!note.exists());
        desktop.turn_off().unwrap();
        assert!(note.exists(), "they stay off after a restart");
        desktop.note_off(false).unwrap();
        assert!(!note.exists());
        desktop.note_off(false).unwrap();
        std::fs::remove_dir_all(&desktop.data).unwrap();
    }

    #[test]
    fn comes_back_after_signing_in_only_if_it_was_on() {
        let desktop = empty("comes-back");
        std::fs::create_dir_all(&desktop.data).unwrap();
        assert!(!desktop.comes_back(Some(true)), "there is no program");
        std::fs::write(&desktop.program, "").unwrap();
        assert!(desktop.comes_back(Some(true)));
        assert!(
            !desktop.comes_back(Some(false)),
            "switched off, maybe in Task Manager"
        );
        assert!(!desktop.comes_back(None));
        desktop.note_off(true).unwrap();
        assert!(
            !desktop.comes_back(Some(true)),
            "the user had turned them off"
        );
        std::fs::remove_dir_all(&desktop.data).unwrap();
    }

    #[test]
    fn a_smooth_the_app_did_not_download_is_left_alone() {
        let desktop = empty("foreign");
        std::fs::create_dir_all(&desktop.downloaded).unwrap();
        let program = desktop.downloaded.join("smooth.exe");
        std::fs::write(&program, "somebody's own").unwrap();
        assert!(
            !desktop
                .replace_downloaded(&desktop.data.join("widgets"))
                .unwrap()
        );
        assert!(program.exists());
        std::fs::remove_dir_all(&desktop.data).unwrap();
    }

    #[test]
    fn finds_the_folders_and_programs_of_this_user() {
        assert!(imp::local_app_data().is_some_and(|path| path.is_dir()));
        assert_eq!(
            imp::program_of(std::process::id()),
            std::env::current_exe().ok()
        );
    }
}
