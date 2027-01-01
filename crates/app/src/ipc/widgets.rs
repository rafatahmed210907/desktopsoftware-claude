// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! IPC commands for the Widgets section (see docs/widgets.md).
//!
//! None of this needs administrator rights, and the widgets never get them.
//! Every change is recorded in the audit log.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use core_model::{AuditOutcome, Privilege};
use core_widgets::PROGRAM;
use core_widgets::desktop::{Desktop, Mode, Status};
use core_widgets::icloud::{Account, SignIn};
use core_widgets::programs::{self, Listed, Program};
use serde_json::{Map, Value, json};
use tauri::{AppHandle, Emitter, Manager};

use crate::audit::AuditService;
use crate::jobs;

#[derive(Default)]
pub struct WidgetState {
    /// Held while the widgets are started, stopped or changed.
    busy: Mutex<()>,
    /// Held while the preview is painted.
    painting: Mutex<()>,
    /// Programs seen so far; `None` until the file was read.
    programs: Mutex<Option<Vec<Program>>>,
    /// The first start has turned them on, and nobody has said so yet.
    introduce: AtomicBool,
    /// Somebody is signing in to iCloud.
    sign_in: Mutex<Option<Arc<SignIn>>>,
}

/// Emitted once the first start of the app has turned the widgets on.
const ON_EVENT: &str = "widgets://first-on";

/// The widgets program next to the installed app. A development build uses
/// what `cargo build --release` made in vendor/smooth.
fn program() -> Option<PathBuf> {
    let shipped = crate::signin::home_dir()?.join(PROGRAM);
    if cfg!(debug_assertions) && !shipped.is_file() {
        let built = concat!(
            env!("CARGO_MANIFEST_DIR"),
            r"\..\..\vendor\smooth\target\release\smooth.exe"
        );
        return Some(PathBuf::from(built));
    }
    Some(shipped)
}

fn desktop() -> Result<Desktop, String> {
    let program = program().ok_or("couldn't find the app's folder")?;
    Desktop::new(program).map_err(|error| error.to_string())
}

fn record(app: &AppHandle, operation: &str, detail: &str, result: &Result<(), String>) {
    let audit = app.state::<AuditService>();
    audit.record(
        operation,
        "end",
        Privilege::Standard,
        match result {
            Ok(()) => AuditOutcome::Success,
            Err(_) => AuditOutcome::Failure,
        },
        audit.hash_path(operation),
        "medium",
        match result {
            Ok(()) => detail.to_owned(),
            Err(error) => format!("{detail}: {error}"),
        },
    );
}

/// Runs one change off the UI thread, records it, and answers with the new
/// state. Changes wait for each other.
async fn change(
    app: AppHandle,
    operation: &'static str,
    detail: String,
    work: impl FnOnce(&Desktop) -> Result<(), core_widgets::WidgetError> + Send + 'static,
) -> Result<Status, String> {
    jobs::blocking(move || {
        let state = app.state::<WidgetState>();
        let _guard = state.busy.lock().unwrap_or_else(|held| held.into_inner());
        let desktop = desktop()?;
        let result = work(&desktop).map_err(|error| error.to_string());
        record(&app, operation, &detail, &result);
        result.map(|()| desktop.status())
    })
    .await
}

/// While the app runs as administrator, Alt+Tab, the Windows key and the other
/// shortcuts of the widgets also work over programs that do. See
/// `core_widgets::keys`.
pub fn hand_over_keys() {
    if let Ok(desktop) = desktop() {
        desktop.hand_over_keys();
    }
}

/// Started by the app as the small process that does this (see
/// `core_widgets::keys::SWITCH`): does nothing else, and ends the process.
/// Must come before anything of the app itself, which would read raw input or
/// open windows.
pub fn help_with_keys_if_asked() {
    if std::env::args().nth(1).as_deref() == Some(core_widgets::keys::SWITCH) {
        std::process::exit(desktop().map_or(1, Desktop::help_with_keys));
    }
}

/// When the app starts: removes the Smooth that version 1.4.0 downloaded, and
/// lets widgets still running from before an update make room for the new ones.
/// `first`: this is the first start of a new installation, which turns them on.
pub fn take_over(app: &AppHandle, first: bool) {
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<WidgetState>();
        let _guard = state.busy.lock().unwrap_or_else(|held| held.into_inner());
        let Ok(desktop) = desktop() else { return };
        let cache = crate::data_dir(&app).join("widgets");
        for (operation, detail, result) in [
            (
                "widgets.replace_download",
                "Removed the downloaded Smooth; the widgets are part of the app now",
                desktop.replace_downloaded(&cache),
            ),
            (
                "widgets.update",
                "Restarted the widgets in their new version",
                desktop.bring_up_to_date(),
            ),
            (
                "widgets.autostart",
                "The widgets are on, so they come back at sign-in",
                desktop.keep_on(),
            ),
        ] {
            match result {
                Ok(false) => {}
                Ok(true) => record(&app, operation, detail, &Ok(())),
                Err(error) => record(&app, operation, detail, &Err(error.to_string())),
            }
        }
        if core_system::autostart::by_windows() {
            let detail = "Started the widgets after signing in";
            match desktop.come_up() {
                Ok(false) => {}
                Ok(true) => record(&app, "widgets.start", detail, &Ok(())),
                Err(error) => record(&app, "widgets.start", detail, &Err(error.to_string())),
            }
            return;
        }
        if !first {
            return;
        }
        // The Store wants people to be asked first; the page does that.
        if core_model::STORE {
            if desktop.is_first() {
                state.introduce.store(true, Ordering::SeqCst);
                let _ = app.emit(ON_EVENT, ());
            }
            return;
        }
        let detail = "Turned the widgets on, as in every new installation";
        match desktop.turn_on_first() {
            Ok(false) => {}
            Ok(true) => {
                record(&app, "widgets.start", detail, &Ok(()));
                state.introduce.store(true, Ordering::SeqCst);
                let _ = app.emit(ON_EVENT, ());
            }
            Err(error) => record(&app, "widgets.start", detail, &Err(error.to_string())),
        }
    });
}

/// True once, after the first start has turned the widgets on. In the edition
/// of the Microsoft Store: at the first start, to ask whether to do that.
#[tauri::command]
pub fn widgets_introduce(state: tauri::State<'_, WidgetState>) -> bool {
    state.introduce.swap(false, Ordering::SeqCst)
}

#[tauri::command]
pub async fn widgets_status() -> Result<Status, String> {
    jobs::blocking(|| Ok(desktop()?.status())).await
}

/// The widgets in one look: their layout, and each picture as a data URL.
#[tauri::command]
pub async fn widgets_render(
    app: AppHandle,
    dark: bool,
    accent: String,
    clock: String,
) -> Result<Value, String> {
    jobs::blocking(move || {
        let state = app.state::<WidgetState>();
        let _guard = state
            .painting
            .lock()
            .unwrap_or_else(|held| held.into_inner());
        let folder = crate::data_dir(&app).join("widget-preview");
        let painted = desktop()?
            .render(&folder, dark, &accent, &clock)
            .map_err(|error| error.to_string())?;
        let encode = base64::engine::general_purpose::STANDARD;
        let images: Map<String, Value> = painted
            .pictures
            .into_iter()
            .map(|(name, png)| {
                let url = format!("data:image/png;base64,{}", encode.encode(png));
                (name, Value::from(url))
            })
            .collect();
        Ok(json!({ "layers": painted.layers, "images": images }))
    })
    .await
}

/// Single cards of the desktop, painted as they are now, for the editor. A
/// picture for each, and what to put behind it.
#[tauri::command]
pub async fn widgets_cards(
    app: AppHandle,
    dark: bool,
    accent: String,
    clock: String,
    cards: Vec<Value>,
) -> Result<Value, String> {
    jobs::blocking(move || {
        let state = app.state::<WidgetState>();
        let _guard = state
            .painting
            .lock()
            .unwrap_or_else(|held| held.into_inner());
        let folder = crate::data_dir(&app).join("widget-cards");
        let painted = desktop()?
            .render_cards(&folder, dark, &accent, &clock, &cards)
            .map_err(|error| error.to_string())?;
        let encode = base64::engine::general_purpose::STANDARD;
        let mut layers = painted.layers;
        for card in layers.as_array_mut().into_iter().flatten() {
            let png = card
                .get("file")
                .and_then(Value::as_str)
                .and_then(|name| painted.pictures.get(name));
            if let (Some(png), Some(card)) = (png.cloned(), card.as_object_mut()) {
                card.remove("file");
                let url = format!("data:image/png;base64,{}", encode.encode(png));
                card.insert("image".to_owned(), Value::from(url));
            }
        }
        Ok(layers)
    })
    .await
}

/// Asks for a picture for a card on the desktop. None: the user changed their mind.
#[tauri::command]
pub async fn widgets_choose_picture() -> Result<Option<String>, String> {
    jobs::blocking(|| core_widgets::picture::choose().map_err(|error| error.to_string())).await
}

/// A browser for the download ring.
#[derive(serde::Serialize)]
pub struct Loader {
    path: String,
    /// Whether it tells how far its downloads are.
    follows: bool,
}

/// Asks for one. None: the user changed their mind.
#[tauri::command]
pub async fn widgets_choose_loader() -> Result<Option<Loader>, String> {
    jobs::blocking(|| {
        let text = |error: core_widgets::WidgetError| error.to_string();
        let Some(path) = core_widgets::picture::choose_program().map_err(text)? else {
            return Ok(None);
        };
        let follows = desktop()?.follows(&path).map_err(text)?;
        Ok(Some(Loader { path, follows }))
    })
    .await
}

/// Lets the user arrange the cards on the desktop itself.
#[tauri::command]
pub async fn widgets_arrange() -> Result<(), String> {
    jobs::blocking(|| desktop()?.arrange().map_err(|error| error.to_string())).await
}

/// Shows a sample call, song, download or message in the motion island.
#[tauri::command]
pub async fn widgets_try_island(what: String) -> Result<(), String> {
    jobs::blocking(move || {
        desktop()?
            .try_island(&what)
            .map_err(|error| error.to_string())
    })
    .await
}

/// Turns the widgets on: `trial` beside the Windows taskbar, otherwise in its
/// place.
#[tauri::command]
pub async fn widgets_start(app: AppHandle, trial: bool) -> Result<Status, String> {
    let (operation, detail, mode) = if trial {
        (
            "widgets.try",
            "Started the widgets beside the taskbar",
            Mode::Trial,
        )
    } else {
        (
            "widgets.start",
            "Started the widgets in place of the taskbar; they come back at sign-in unless that is switched off",
            Mode::Full,
        )
    };
    change(app, operation, detail.to_owned(), move |desktop| {
        desktop.turn_on(mode)
    })
    .await
}

/// Turns the widgets off and brings the Windows taskbar back.
#[tauri::command]
pub async fn widgets_stop(app: AppHandle) -> Result<Status, String> {
    let detail = "Stopped the widgets and restored the taskbar";
    change(app, "widgets.stop", detail.to_owned(), Desktop::turn_off).await
}

/// Keeps a settings file that can't be read and starts with a new one.
#[tauri::command]
pub async fn widgets_repair(app: AppHandle) -> Result<Status, String> {
    let detail = "Replaced a settings file that couldn't be read; the old one is kept";
    change(app, "widgets.repair", detail.to_owned(), Desktop::repair).await
}

/// Changes settings. Running widgets show them at once.
#[tauri::command]
pub async fn widgets_configure(
    app: AppHandle,
    patch: Map<String, Value>,
) -> Result<Status, String> {
    let names: Vec<&str> = patch.keys().map(String::as_str).collect();
    let detail = format!("Changed widget settings: {}", names.join(", "));
    // The statistics and the keys on the screen wait just as long.
    let waits = ["desktopIconsAfter", "idleScreensOff", "idleWakeClick"]
        .iter()
        .any(|name| patch.contains_key(*name));
    let done = change(app.clone(), "widgets.configure", detail, move |desktop| {
        desktop.configure(&patch)
    })
    .await;
    if waits {
        crate::idle::sync(&app);
    }
    done
}

/// After how many seconds without input nobody is there. One time for all.
pub fn idle_after() -> u32 {
    desktop().map_or(30, |desktop| desktop.idle_after())
}

/// Whether only a key or a click ends that.
pub fn wakes_by_click() -> bool {
    desktop().is_ok_and(|desktop| desktop.wakes_by_click())
}

/// The keys of the screens that stay as they are then.
pub fn idle_screens_off() -> Vec<String> {
    desktop().map_or_else(|_| Vec::new(), |desktop| desktop.idle_screens_off())
}

/// Starts the widgets with Windows, or no longer.
#[tauri::command]
pub async fn widgets_autostart(app: AppHandle, enabled: bool) -> Result<Status, String> {
    let detail = format!("Start with Windows: {}", if enabled { "on" } else { "off" });
    change(app, "widgets.autostart", detail, move |desktop| {
        desktop.set_start_with_windows(enabled)
    })
    .await
}

/// Programs that were open while the app ran. Only file names and what the
/// programs call themselves, kept on this PC.
fn programs_path(app: &AppHandle) -> PathBuf {
    crate::data_dir(app).join("programs.json")
}

/// Notes the programs that are open now, and lists all known ones.
fn note_programs(app: &AppHandle) -> Result<Vec<Listed>, String> {
    let state = app.state::<WidgetState>();
    let mut known = state
        .programs
        .lock()
        .unwrap_or_else(|held| held.into_inner());
    let path = programs_path(app);
    if known.is_none() {
        // Damaged, it starts anew: whatever is opened again is back.
        *known = Some(crate::store::read(&path).ok().flatten().unwrap_or_default());
    }
    let known = known.get_or_insert_default();
    let open = programs::open();
    if programs::remember(known, &open) {
        crate::store::write(&path, known).map_err(|error| error.to_string())?;
    }
    Ok(programs::list(known, &open))
}

/// Looks for new programs for as long as the app runs, also in the tray.
pub fn watch_programs(app: &AppHandle) {
    const EVERY: std::time::Duration = std::time::Duration::from_secs(20);
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            if let Err(error) = note_programs(&app) {
                tracing::debug!(%error, "could not note the open programs");
            }
            std::thread::sleep(EVERY);
        }
    });
}

/// All programs seen so far, games left out, those that are open first.
#[tauri::command]
pub async fn widgets_programs(app: AppHandle) -> Result<Vec<Listed>, String> {
    jobs::blocking(move || note_programs(&app)).await
}

/// The apps that come with Windows and are on this PC.
#[tauri::command]
pub async fn widgets_windows_apps() -> Result<Vec<Listed>, String> {
    jobs::blocking(|| {
        Ok(programs::list(
            &core_widgets::windows_apps::installed(),
            &programs::open(),
        ))
    })
    .await
}

/// Takes a closed program off the list. It is back once it is opened again.
#[tauri::command]
pub async fn widgets_forget_program(app: AppHandle, file: String) -> Result<Vec<Listed>, String> {
    jobs::blocking(move || {
        {
            let state = app.state::<WidgetState>();
            let mut known = state
                .programs
                .lock()
                .unwrap_or_else(|held| held.into_inner());
            if let Some(known) = known.as_mut() {
                known.retain(|program| program.file != file);
                crate::store::write(&programs_path(&app), known)
                    .map_err(|error| error.to_string())?;
            }
        }
        note_programs(&app)
    })
    .await
}

/// Towns of that name, for the weather. Asks Open-Meteo.
#[tauri::command]
pub async fn widgets_towns(name: String) -> Result<Vec<core_widgets::towns::Town>, String> {
    jobs::blocking(move || core_widgets::towns::find(&name).map_err(|error| error.to_string()))
        .await
}

/// The Apple account of the widgets.
#[tauri::command]
pub async fn widgets_icloud() -> Result<Account, String> {
    jobs::blocking(|| desktop()?.icloud().map_err(|error| error.to_string())).await
}

fn signing_in(app: &AppHandle) -> std::sync::MutexGuard<'_, Option<Arc<SignIn>>> {
    let state = app.state::<WidgetState>().inner();
    state
        .sign_in
        .lock()
        .unwrap_or_else(|held| held.into_inner())
}

/// One step of signing in. Answers with what Apple wants next: `code`, `key`
/// or `done`; then the widgets show what is in iCloud. Neither the address nor
/// the password is logged.
async fn sign_in_step(
    app: AppHandle,
    work: impl FnOnce(&SignIn) -> Result<String, core_widgets::WidgetError> + Send + 'static,
) -> Result<String, String> {
    let now = signing_in(&app).clone();
    let now = now.ok_or("Signing in was interrupted. Start again.")?;
    let step = jobs::blocking(move || work(&now).map_err(|error| error.to_string())).await?;
    if step == "done" {
        signing_in(&app).take();
        let detail = "Signed in to iCloud for the widgets";
        change(app, "widgets.icloud", detail.to_owned(), |desktop| {
            desktop.icloud_show(true)
        })
        .await?;
    }
    Ok(step)
}

#[tauri::command]
pub async fn widgets_icloud_sign_in(
    app: AppHandle,
    account: String,
    password: String,
) -> Result<String, String> {
    let next = jobs::blocking(|| {
        desktop()?
            .icloud_sign_in()
            .map_err(|error| error.to_string())
    })
    .await?;
    *signing_in(&app) = Some(Arc::new(next));
    sign_in_step(app, move |now| now.with_password(&account, &password)).await
}

/// The code from another device of the user, or another one if it is empty.
#[tauri::command]
pub async fn widgets_icloud_code(app: AppHandle, code: String) -> Result<String, String> {
    sign_in_step(app, move |now| {
        if code.is_empty() {
            now.another_code()
        } else {
            now.with_code(&code)
        }
    })
    .await
}

/// The security key that was asked for is touched now.
#[tauri::command]
pub async fn widgets_icloud_key(app: AppHandle) -> Result<String, String> {
    sign_in_step(app, SignIn::with_key).await
}

#[tauri::command]
pub async fn widgets_icloud_cancel(app: AppHandle) -> Result<(), String> {
    let now = signing_in(&app).take();
    jobs::blocking(move || {
        if let Some(now) = now {
            now.cancel();
        }
        Ok(())
    })
    .await
}

/// Shows what is in iCloud in the widgets, or no longer, while staying signed in.
#[tauri::command]
pub async fn widgets_icloud_show(app: AppHandle, on: bool) -> Result<Status, String> {
    let detail = format!("iCloud in the widgets: {}", if on { "on" } else { "off" });
    change(app, "widgets.icloud", detail, move |desktop| {
        desktop.icloud_show(on)
    })
    .await
}

#[tauri::command]
pub async fn widgets_icloud_sign_out(app: AppHandle) -> Result<Status, String> {
    let detail = "Signed out of iCloud; everything stays there";
    change(
        app,
        "widgets.icloud",
        detail.to_owned(),
        Desktop::icloud_sign_out,
    )
    .await
}

/// Opens the widgets' own settings window.
#[tauri::command]
pub async fn widgets_open_settings() -> Result<(), String> {
    jobs::blocking(|| {
        desktop()?
            .open_settings()
            .map_err(|error| error.to_string())
    })
    .await
}
