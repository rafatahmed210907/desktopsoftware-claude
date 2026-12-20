// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Notification-area (system tray) icon and "Close to tray".
//!
//! The icon lives next to the clock like other background apps. Left-click
//! opens the window; the menu offers Open, the Close-to-tray toggle and
//! Quit. With Close to tray on, the window's close button hides the window
//! and the app keeps running here; with it off, closing exits.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime, WindowEvent};
use tauri_plugin_notification::NotificationExt;

use crate::settings::{SettingsPatch, SettingsStore};

const MENU_OPEN: &str = "tray-open";
const MENU_CLOSE_TO_TRAY: &str = "tray-close-to-tray";
const MENU_QUIT: &str = "tray-quit";

/// Shows the "still running" hint only the first time per session.
static HINT_SHOWN: AtomicBool = AtomicBool::new(false);

/// Brings the main window back from the tray, minimized or behind others.
pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn close_to_tray(app: &AppHandle) -> bool {
    app.try_state::<SettingsStore>()
        .is_some_and(|store| store.get().close_to_tray)
}

/// Creates the tray icon. Call once from `setup`.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(
        app,
        MENU_OPEN,
        "Open All-in-One Utility",
        true,
        None::<&str>,
    )?;
    let toggle = CheckMenuItem::with_id(
        app,
        MENU_CLOSE_TO_TRAY,
        "Close to tray",
        true,
        close_to_tray(app),
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit", true, None::<&str>)?;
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

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Windows All-in-One Utility")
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
        let _ = app
            .notification()
            .builder()
            .title("Still running in the background")
            .body("All-in-One Utility is in the notification area. Turn off Close to tray in Settings to quit when you close the window.")
            .show();
    }
}
