// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Notification-area (system tray) icon and "Close to tray".
//!
//! The icon lives next to the clock like other background apps. Left-click
//! opens the window; the menu offers Open, the Close-to-tray toggle and
//! Quit. With Close to tray on, the window's close button hides the window
//! and the app keeps running here; with it off, closing exits.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use crate::lang::{Text, text};
use crate::settings::{SettingsPatch, SettingsStore};

const MENU_OPEN: &str = "tray-open";
const MENU_CLOSE_TO_TRAY: &str = "tray-close-to-tray";
const MENU_QUIT: &str = "tray-quit";

/// Shows the "still running" hint only the first time per session.
static HINT_SHOWN: AtomicBool = AtomicBool::new(false);

/// The main window is being made right now.
static OPENING: AtomicBool = AtomicBool::new(false);

/// Where the page was when it was let go, for the page that comes next.
static LEFT_AT: Mutex<Option<String>> = Mutex::new(None);

/// Brings the main window back from the tray, minimized or behind others. It
/// is made anew when its page was let go, or when there was none yet.
pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        return;
    }
    if OPENING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    // Not on the main thread, which has to answer while the window is made.
    std::thread::spawn(move || {
        match open_main_window(&app) {
            Ok(window) => {
                let _ = window.set_focus();
            }
            Err(error) => tracing::error!(%error, "could not open the main window"),
        }
        OPENING.store(false, Ordering::SeqCst);
    });
}

/// Makes the main window as tauri.conf.json describes it.
pub fn open_main_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let mut config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == "main")
        .cloned()
        .ok_or(tauri::Error::WindowNotFound)?;
    if let Some(place) = LEFT_AT.lock().unwrap().take() {
        config.url = WebviewUrl::App(PathBuf::from(format!("index.html#{place}")));
    }
    let builder = WebviewWindowBuilder::from_config(app, &config)?.title(core_model::APP_NAME);
    // Before Windows 11 nothing of Windows fills the window until the page is
    // there: on a slow PC it would be an empty frame for seconds.
    let builder = match app.try_state::<SettingsStore>() {
        Some(store) if crate::ipc::window::is_opaque() => builder
            .transparent(false)
            .background_color(crate::ipc::window::ground(&store.get().mode)),
        _ => builder,
    };
    let window = crate::with_engine(builder).build()?;
    // The native backdrop comes before the page, so that the transparent
    // window never flashes empty.
    if let Some(store) = app.try_state::<SettingsStore>() {
        let saved = store.get();
        crate::ipc::window::apply_backdrop(&window, &saved.backdrop, &saved.mode);
    }
    Ok(window)
}

/// The page is in the tray and has nothing left to do: closes it, which gives
/// back the memory of the browser engine. `place` is what the next page gets
/// to be where this one was. Returns whether it was closed.
#[tauri::command]
pub async fn window_let_go(window: WebviewWindow, place: String) -> bool {
    let hidden = !window.is_visible().unwrap_or(true);
    if window.label() != "main" || !hidden || !is_place(&place) {
        return false;
    }
    *LEFT_AT.lock().unwrap() = Some(place);
    let closed = window.destroy().is_ok();
    if closed {
        // What only that page could still ask for.
        let app = window.app_handle();
        crate::ipc::files::forget_scan(app);
        crate::ipc::maintenance::forget_plans(app);
        // The browser engine needs a moment to end.
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(5));
            give_back();
        });
    }
    closed
}

/// After the start, without a window: most of what the start needed is never
/// looked at again.
pub fn rest_soon(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(20));
        if app.get_webview_window("main").is_none() {
            give_back();
        }
    });
}

/// Hands memory back to Windows that is free but kept by the heaps for the
/// next time, and what nobody has looked at since. Without a page there is no
/// next time for long.
#[cfg(windows)]
fn give_back() {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Memory::{
        GetProcessHeaps, HEAP_FLAGS, HeapCompact, HeapOptimizeResources, HeapSetInformation,
    };
    use windows::Win32::System::SystemServices::{
        HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION, HEAP_OPTIMIZE_RESOURCES_INFORMATION,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
    let how = HEAP_OPTIMIZE_RESOURCES_INFORMATION {
        Version: HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION,
        Flags: 0,
    };
    let mut heaps = [HANDLE::default(); 64];
    // Safe: the heaps of this process, which it may shrink at any time.
    unsafe {
        let _ = HeapSetInformation(
            None,
            HeapOptimizeResources,
            Some((&raw const how).cast()),
            size_of_val(&how),
        );
        let count = (GetProcessHeaps(&mut heaps) as usize).min(heaps.len());
        for heap in &heaps[..count] {
            HeapCompact(*heap, HEAP_FLAGS(0));
        }
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}
#[cfg(not(windows))]
fn give_back() {}

/// Names and values as in a query, nothing that could lead to another page.
fn is_place(text: &str) -> bool {
    text.len() <= 200
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "=&.-".contains(c))
}

fn close_to_tray(app: &AppHandle) -> bool {
    app.try_state::<SettingsStore>()
        .is_some_and(|store| store.get().close_to_tray)
}

/// What the menu has to say, kept for a change of the language.
struct Entries {
    open: MenuItem<tauri::Wry>,
    toggle: CheckMenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
}

/// Says the menu again in the language of the app.
pub fn speak(app: &AppHandle) {
    if let Some(entries) = app.try_state::<Entries>() {
        let _ = entries.open.set_text(text(app, Text::Open));
        let _ = entries.toggle.set_text(text(app, Text::CloseToTray));
        let _ = entries.quit.set_text(text(app, Text::Quit));
    }
}

/// Creates the tray icon. Call once from `setup`.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, MENU_OPEN, text(app, Text::Open), true, None::<&str>)?;
    let toggle = CheckMenuItem::with_id(
        app,
        MENU_CLOSE_TO_TRAY,
        text(app, Text::CloseToTray),
        true,
        close_to_tray(app),
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, MENU_QUIT, text(app, Text::Quit), true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &separator,
            &toggle,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    app.manage(Entries {
        open: open.clone(),
        toggle: toggle.clone(),
        quit: quit.clone(),
    });

    let mut builder = TrayIconBuilder::with_id("main")
        // Windows shows no "&" in these.
        .tooltip(core_model::APP_NAME.replace(" & ", " and "))
        .menu(&menu)
        // Left-click opens the window; the menu is on right-click.
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            MENU_OPEN => show_main_window(app),
            MENU_CLOSE_TO_TRAY => {
                if let Some(store) = app.try_state::<SettingsStore>() {
                    let next = !store.get().close_to_tray;
                    let _ = store.update(SettingsPatch {
                        close_to_tray: Some(next),
                        ..Default::default()
                    });
                    let _ = toggle.set_checked(next);
                }
            }
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Windows 11 hides new tray icons in the overflow menu. Once Explorer has
/// registered ours (it takes a moment), show it on the taskbar unless the
/// user has already chosen shown or hidden in Settings.
pub fn keep_visible() {
    // What a package writes to the registry, Explorer does not see.
    if core_model::STORE {
        return;
    }
    std::thread::spawn(|| {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        for _ in 0..10 {
            std::thread::sleep(std::time::Duration::from_millis(1_500));
            match core_system::tray_visibility::promote_once(&exe) {
                Ok(core_system::tray_visibility::Promotion::NotRegistered) => continue,
                Ok(core_system::tray_visibility::Promotion::Promoted) => {
                    tracing::info!("tray icon shown on the taskbar");
                    return;
                }
                Ok(core_system::tray_visibility::Promotion::UserChoiceKept) => return,
                Err(error) => {
                    tracing::warn!(%error, "could not update tray icon visibility");
                    return;
                }
            }
        }
    });
}

/// Window close button: hide to the tray when the setting is on.
pub fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    // Only the main window goes to the tray; the overlay windows really close.
    if window.label() != "main" {
        return;
    }
    let app = window.app_handle();
    if !close_to_tray(app) {
        // Quitting: don't leave the overlay windows running on their own.
        app.exit(0);
        return;
    }
    api.prevent_close();
    let _ = window.hide();
    if !HINT_SHOWN.swap(true, Ordering::Relaxed) {
        let _ = crate::toast::show(
            app,
            &text(app, Text::StillRunning),
            &text(app, Text::HowToQuit),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::is_place;

    #[test]
    fn a_place_is_only_names_and_values() {
        assert!(is_place("view=diskExplorer&later=1.7.0"));
        for other in ["/etc", "a#b", "a%20b", "javascript:x"] {
            assert!(!is_place(other), "{other}");
        }
    }
}
