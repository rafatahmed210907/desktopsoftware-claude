// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Root GPUI entity: the app shell.
//!
//! The window is drawn entirely by us (custom title bar, navigation rail,
//! content area and status bar), in the spirit of modern desktop apps such as
//! Zed and Discord: dark layered surfaces, one accent color, dense but airy
//! typography.

use std::collections::HashSet;

use core_model::{AuditEntry, DebloatItem, DiskInfo, SystemSnapshot};
use gpui::{
    App, Bounds, Context, Div, Entity, FocusHandle, Focusable, FontWeight, Global, IntoElement,
    ParentElement, Pixels, Render, Rgba, SharedString, Stateful, Styled, Window, WindowControlArea,
    div, fill, point, prelude::*, px, relative, rgb, size,
};

use core_metrics::providers::DiskProvider as _;

use super::input::{self, TextField};
use super::theme::{
    self, FONT_ICONS, FONT_MONO, FONT_UI, RADIUS, RADIUS_LG, RADIUS_SM, accent, accent_bright, bad,
    border, border_strong, cyan, faint, good, icons, muted, sidebar, surface, surface_2, surface_3,
    text, violet, warn, white, with_alpha,
};
use crate::Services;
use crate::ipc::{debloat, maintenance, updater};

/// Height of the custom title bar.
const TITLEBAR_HEIGHT: f32 = 40.0;
/// Width of the navigation rail.
const SIDEBAR_WIDTH: f32 = 220.0;
/// Height of the chart drawn on the dashboard.
const CHART_HEIGHT: f32 = 120.0;

/// Global holding the latest metrics sample; observers are woken when it is
/// written from the sampler thread (`App::set_global` on the foreground).
#[derive(Default)]
pub struct LatestSnapshot(pub Option<SystemSnapshot>);

impl Global for LatestSnapshot {}

/// Registers key bindings. Call once before opening a window.
pub fn init(cx: &mut App) {
    input::bind_keys(cx);
}

/// One navigable section.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Dashboard,
    Cleaner,
    Startup,
    Debloat,
    Updater,
    Audit,
    Settings,
}

impl View {
    fn label(self) -> &'static str {
        match self {
            View::Dashboard => "Dashboard",
            View::Cleaner => "Cleaner",
            View::Startup => "Startup",
            View::Debloat => "Debloat",
            View::Updater => "Updates",
            View::Audit => "Audit log",
            View::Settings => "Settings",
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            View::Dashboard => icons::HOME,
            View::Cleaner => icons::TRASH,
            View::Startup => icons::PLAY,
            View::Debloat => icons::REPAIR,
            View::Updater => icons::SYNC,
            View::Audit => icons::HISTORY,
            View::Settings => icons::SETTINGS,
        }
    }

    fn header(self) -> (&'static str, &'static str) {
        match self {
            View::Dashboard => ("Dashboard", "System health at a glance"),
            View::Cleaner => (
                "Cleaner",
                "Reclaim disk space - cleaned files are quarantined first",
            ),
            View::Startup => ("Startup", "Programs that launch with Windows"),
            View::Debloat => ("Debloat", "Trim Windows features and telemetry"),
            View::Updater => ("Updates", "Keep the utility up to date"),
            View::Audit => ("Audit log", "Every privileged action, recorded"),
            View::Settings => ("Settings", "Preferences and data locations"),
        }
    }
}

/// A captioned group of navigation entries.
struct NavGroup {
    caption: &'static str,
    views: &'static [View],
}

const NAV_GROUPS: &[NavGroup] = &[
    NavGroup {
        caption: "Overview",
        views: &[View::Dashboard],
    },
    NavGroup {
        caption: "Optimize",
        views: &[View::Cleaner, View::Startup, View::Debloat],
    },
    NavGroup {
        caption: "Activity",
        views: &[View::Updater, View::Audit],
    },
];

/// Root application state.
pub struct UtilityApp {
    services: Entity<Services>,
    view: View,
    disks: Vec<DiskInfo>,
    debloat_items: Vec<DebloatItem>,
    selected_tweaks: HashSet<SharedString>,
    search: Entity<TextField>,
    query: SharedString,
    /// Category chip selected in the debloat view, if any.
    category_filter: Option<SharedString>,
    audit_entries: Vec<AuditEntry>,
    status: SharedString,
    focus_handle: FocusHandle,
    latest: Option<SystemSnapshot>,
    /// Rolling CPU usage percentages for the chart.
    cpu_history: Vec<f32>,
    /// Rolling memory usage percentages for the chart.
    mem_history: Vec<f32>,
    /// Pending background disk scan, if one is running.
    disk_rx: Option<async_channel::Receiver<Vec<DiskInfo>>>,
}

impl UtilityApp {
    /// Replaces the status line and repaints.
    fn set_status(&mut self, text: String, cx: &mut Context<Self>) {
        self.status = text.into();
        cx.notify();
    }

    /// Applies a settings patch through the services entity and repaints.
    fn apply_settings(&mut self, patch: crate::settings::SettingsPatch, cx: &mut Context<Self>) {
        let result = self
            .services
            .update(cx, |services, _| services.settings.update(patch));
        match result {
            Ok(_) => cx.notify(),
            Err(error) => tracing::warn!(%error, "settings update failed"),
        }
    }

    /// Builds the root entity, loading initial data from the services.
    pub fn new(services: Entity<Services>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search: Entity<TextField> = TextField::new_in(cx, "Search tweaks…");
        let debloat_items = debloat::debloat_list();

        cx.observe_global::<LatestSnapshot>(|this, cx| {
            if let Some(snapshot) = cx.global::<LatestSnapshot>().0.clone() {
                this.cpu_history.push(snapshot.cpu.usage_percent);
                this.mem_history.push(snapshot.memory.usage_percent);
                if this.cpu_history.len() > 300 {
                    this.cpu_history.remove(0);
                    this.mem_history.remove(0);
                }
                this.latest = Some(snapshot);
            }
            cx.notify();
        })
        .detach();

        // The search field owns its text; mirror it into `query` so the
        // debloat list filters as the user types.
        cx.observe(&search, |this, search, cx| {
            let text = search.read(cx).content();
            if this.query != text {
                this.query = text;
                cx.notify();
            }
        })
        .detach();

        Self {
            services,
            view: View::Dashboard,
            disks: Vec::new(),
            debloat_items,
            selected_tweaks: HashSet::new(),
            search,
            query: SharedString::default(),
            category_filter: None,
            audit_entries: Vec::new(),
            status: SharedString::default(),
            focus_handle: cx.focus_handle(),
            latest: None,
            cpu_history: Vec::new(),
            mem_history: Vec::new(),
            disk_rx: None,
        }
    }

    fn set_view(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
        if view == View::Audit {
            self.audit_entries = self.services.read(cx).audit.recent(200);
        }
        cx.notify();
    }

    /// Scans disks off the UI thread. Call once the window is open: the WMI
    /// query is slow, and running it while GPUI holds the app borrow crashes
    /// the frame. Results arrive on a foreground task and repaint.
    pub fn start_disk_scan(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.disk_rx.is_some() {
            return;
        }
        let (tx, rx) = async_channel::bounded::<Vec<DiskInfo>>(1);
        cx.background_executor()
            .spawn(async move {
                let mut disks = core_metrics::providers::disk::SystemDiskProvider::new().list();
                core_metrics::providers::smart::enrich(&mut disks);
                // The receiver only closes at shutdown; dropping is fine there.
                let _ = tx.send(disks).await;
            })
            .detach();
        self.disk_rx = Some(rx.clone());
        cx.spawn(
            async move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                while let Ok(disks) = rx.recv().await {
                    this.update(cx, |this, cx| {
                        this.disks = disks;
                        this.disk_rx = None;
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Rescans disks in the background (see [`Self::start_disk_scan`]).
    fn refresh_disks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.start_disk_scan(window, cx);
    }

    fn toggle_tweak(&mut self, id: SharedString, cx: &mut Context<Self>) {
        if !self.selected_tweaks.remove(&id) {
            self.selected_tweaks.insert(id);
        }
        cx.notify();
    }

    // -- Shell -------------------------------------------------------------

    /// Custom title bar: brand on the left, window controls on the right.
    fn titlebar(&self, window: &Window) -> Div {
        let maximized = window.is_maximized();
        div()
            .flex()
            .items_center()
            .h(px(TITLEBAR_HEIGHT))
            .flex_shrink_0()
            .bg(sidebar())
            .border_b_1()
            .border_color(border())
            .child(
                div()
                    .id("titlebar-drag")
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .pl(px(12.))
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .flex_shrink_0()
                            .size(px(20.))
                            .rounded(px(6.))
                            .bg(gpui::linear_gradient(
                                135.,
                                gpui::linear_color_stop(accent(), 0.),
                                gpui::linear_color_stop(violet(), 1.),
                            ))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .font_family(FONT_ICONS)
                                    .text_size(px(10.))
                                    .text_color(white())
                                    .child(icons::REPAIR),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("All-in-One Utility"),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(faint())
                            .child(format!("· {}", self.view.label())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .flex_shrink_0()
                    .child(window_button(
                        icons::MINIMIZE,
                        WindowControlArea::Min,
                        false,
                    ))
                    .child(window_button(
                        if maximized {
                            icons::RESTORE
                        } else {
                            icons::MAXIMIZE
                        },
                        WindowControlArea::Max,
                        false,
                    ))
                    .child(window_button(icons::CLOSE, WindowControlArea::Close, true)),
            )
    }

    /// Navigation rail: grouped sections plus a footer.
    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let current = self.view;
        let mut nav = div()
            .id("sidebar-nav")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(10.))
            .gap(px(2.));

        for group in NAV_GROUPS {
            nav = nav.child(
                div()
                    .px(px(10.))
                    .pt(px(14.))
                    .pb(px(5.))
                    .text_size(px(9.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(faint())
                    .child(group.caption.to_uppercase()),
            );
            for &view in group.views {
                nav = nav.child(nav_item(view, view == current, cx));
            }
        }

        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .bg(sidebar())
            .border_r_1()
            .border_color(border())
            .child(nav)
            .child(self.sidebar_footer(cx))
    }

    fn sidebar_footer(&self, cx: &mut Context<Self>) -> Div {
        let live = self.latest.is_some();
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(10.))
            .border_t_1()
            .border_color(border())
            .child(nav_item(View::Settings, self.view == View::Settings, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(10.))
                    .py(px(6.))
                    .text_size(px(10.))
                    .text_color(faint())
                    .child(format!("v{}", env!("CARGO_PKG_VERSION")))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .child(div().size(px(6.)).rounded(px(3.)).bg(if live {
                                good()
                            } else {
                                faint()
                            }))
                            .child(if live { "Live" } else { "Idle" }),
                    ),
            )
    }

    /// Page title, subtitle and the live indicator.
    fn content_header(&self) -> Div {
        let (title, subtitle) = self.view.header();
        let live = self.latest.is_some();
        div()
            .flex()
            .items_end()
            .justify_between()
            .gap(px(16.))
            .px(px(18.))
            .pt(px(14.))
            .pb(px(10.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(div().text_size(px(11.)).text_color(muted()).child(subtitle)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .flex_shrink_0()
                    .pb(px(2.))
                    .child(div().size(px(6.)).rounded(px(3.)).bg(if live {
                        good()
                    } else {
                        warn()
                    }))
                    .child(div().text_size(px(10.)).text_color(faint()).child(if live {
                        "Live metrics"
                    } else {
                        "Waiting for metrics"
                    })),
            )
    }

    /// Bottom bar: last action result on the left, environment on the right.
    fn status_bar(&self, cx: &mut Context<Self>) -> Div {
        let data_dir = self.services.read(cx).data_dir.display().to_string();
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .h(px(26.))
            .flex_shrink_0()
            .px(px(12.))
            .border_t_1()
            .border_color(border())
            .bg(sidebar())
            .text_size(px(10.))
            .text_color(faint())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    .child(
                        div()
                            .font_family(FONT_ICONS)
                            .text_size(px(9.))
                            .child(icons::INFO),
                    )
                    .child(div().whitespace_nowrap().text_ellipsis().child(
                        if self.status.is_empty() {
                            SharedString::from("Ready")
                        } else {
                            self.status.clone()
                        },
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .flex_shrink_0()
                    .child(
                        div()
                            .max_w(px(380.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(FONT_MONO)
                            .child(data_dir),
                    )
                    .child(div().h(px(10.)).w(px(1.)).bg(border()))
                    .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
            )
    }

    // -- Views -------------------------------------------------------------

    fn dashboard(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(snapshot) = self.latest.clone() else {
            return div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(self.greeting())
                .child(panel(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(8.))
                        .p(px(44.))
                        .child(icon_badge(icons::SYNC, accent(), 36.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .child("Waiting for the first sample…"),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(muted())
                                .child("Metrics arrive once per second from the system sampler."),
                        ),
                ));
        };

        let (score, score_label, score_color) = health_score(&snapshot, &self.disks);

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(self.greeting())
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .child(self.health_card(score, score_label, score_color))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .gap(px(12.))
                                    .child(self.cpu_card(&snapshot).flex_1().min_w_0())
                                    .child(self.gpu_card(&snapshot)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(12.))
                                    .child(self.ram_card(&snapshot).flex_1().min_w_0())
                                    .child(self.storage_card(window, cx)),
                            ),
                    ),
            )
            .child(self.performance_panel(snapshot.clone()))
            .child(self.quick_actions(cx))
    }

    /// Big greeting above the dashboard grid.
    fn greeting(&self) -> Div {
        let user = std::env::var("USERNAME").unwrap_or_else(|_| "there".to_owned());
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .pt(px(14.))
            .child(
                div()
                    .text_size(px(24.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("Welcome back, {user}")),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(muted())
                    .child("Here's how your PC is running today."),
            )
    }

    /// Tall health card: status pill, gradient thermometer and disk health.
    fn health_card(&self, score: u32, label: &'static str, color: Rgba) -> Div {
        let fraction = score as f32 / 100.0;
        let segments = 44;
        let bar = div()
            .w(px(10.))
            .rounded(px(5.))
            .bg(surface_2())
            .overflow_hidden()
            .flex()
            .flex_col()
            .children((0..segments).rev().map(move |index| {
                let t = index as f32 / (segments - 1) as f32;
                let filled = t <= fraction;
                div()
                    .flex_1()
                    .w_full()
                    .when(filled, |el| el.bg(health_gradient(t)))
            }));
        let ticks = div()
            .flex()
            .flex_col()
            .justify_between()
            .py(px(2.))
            .children((0..24).map(|index| {
                div()
                    .h(px(1.))
                    .w(px(if index % 4 == 0 { 6. } else { 3. }))
                    .bg(with_alpha(text(), 0.22))
            }));

        panel(
            div()
                .w(px(190.))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(px(10.))
                .p(px(14.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(card_header(icons::CHECK, "Health"))
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format!("{score}%")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(div().size(px(6.)).rounded(px(3.)).bg(color))
                        .child(div().text_size(px(10.5)).text_color(color).child(label)),
                )
                .child(
                    div()
                        .flex()
                        .items_stretch()
                        .gap(px(7.))
                        .flex_1()
                        .min_h(px(120.))
                        .child(bar)
                        .child(ticks),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .when(self.disks.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(faint())
                                    .child("Scanning disks…"),
                            )
                        })
                        .children(self.disks.iter().take(3).map(|disk| {
                            let (label, color) = health(&disk.health);
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .text_size(px(9.5))
                                .child(
                                    div()
                                        .min_w_0()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_color(muted())
                                        .child(format!(
                                            "{} {}",
                                            disk.mount,
                                            disk_kind_label(disk.kind)
                                        )),
                                )
                                .child(div().flex_shrink_0().text_color(color).child(label))
                        })),
                ),
        )
    }

    /// Wide CPU card with a semicircle temperature gauge.
    fn cpu_card(&self, snapshot: &SystemSnapshot) -> Div {
        let usage = snapshot.cpu.usage_percent;
        let temp = metric_text(&snapshot.cpu.temperature_c, |v| format!("{v:.0}"));
        let has_temp = snapshot.cpu.temperature_c.is_available();
        panel(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .p(px(14.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(card_header(icons::SETTINGS, "CPU"))
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(faint())
                                .child(format!("{usage:.0}% usage")),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(muted())
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(snapshot.cpu.name.clone()),
                )
                .child(
                    div()
                        .relative()
                        .h(px(96.))
                        .w_full()
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .right_0()
                                .bottom_0()
                                .child(semicircle_gauge(accent(), cyan(), 36)),
                        )
                        .child(gauge_overlay(
                            if has_temp { &temp } else { "—" },
                            "°C",
                            "Temperature",
                        )),
                ),
        )
    }

    /// Wide RAM card with a semicircle utilization gauge.
    fn ram_card(&self, snapshot: &SystemSnapshot) -> Div {
        let memory = &snapshot.memory;
        let total_gb = memory.total_mb as f32 / 1024.0;
        let used_gb = memory.used_mb as f32 / 1024.0;
        let swap = if memory.swap_total_mb > 0 {
            format!(
                " · swap {:.1} of {:.1} GB",
                memory.swap_used_mb as f32 / 1024.0,
                memory.swap_total_mb as f32 / 1024.0
            )
        } else {
            String::new()
        };
        panel(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .p(px(14.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(card_header(icons::SYNC, "RAM"))
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(faint())
                                .child(format!("{used_gb:.1} of {total_gb:.0} GB")),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(muted())
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(format!("{total_gb:.0} GB total{swap}")),
                )
                .child(
                    div()
                        .relative()
                        .h(px(96.))
                        .w_full()
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .right_0()
                                .bottom_0()
                                .child(semicircle_gauge(warn(), bad(), 36)),
                        )
                        .child(gauge_overlay(
                            &format!("{:.0}", memory.usage_percent),
                            "%",
                            "Utilization",
                        )),
                ),
        )
    }

    /// Narrow GPU summary card.
    fn gpu_card(&self, snapshot: &SystemSnapshot) -> Div {
        let gpu = &snapshot.gpu;
        let usage = metric_text(&gpu.usage_percent, |v| format!("{v:.0}"));
        let temp = metric_text(&gpu.temperature_c, |v| format!("{v:.0}°C"));
        let vram = match (gpu.memory_used_mb.value(), gpu.memory_total_mb.value()) {
            (Some(used), Some(total)) => format!(
                " · {:.1}/{:.1} GB",
                *used as f32 / 1024.0,
                *total as f32 / 1024.0
            ),
            _ => String::new(),
        };
        panel(
            div()
                .w(px(210.))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(px(4.))
                .p(px(14.))
                .child(card_header(icons::MONITOR, "GPU"))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(muted())
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(gpu.name.clone()),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .flex()
                        .items_end()
                        .gap(px(3.))
                        .child(
                            div()
                                .text_size(px(24.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(usage),
                        )
                        .child(div().text_size(px(10.)).text_color(muted()).child("%")),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(faint())
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(format!("{temp}{vram}")),
                ),
        )
    }

    /// Narrow storage card with per-disk usage bars.
    fn storage_card(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let disks = self.disks.clone();
        let count = disks.len();
        panel(
            div()
                .w(px(210.))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(14.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(card_header(icons::FOLDER, "Storage"))
                        .child(
                            div()
                                .id("refresh-disks")
                                .font_family(FONT_ICONS)
                                .text_size(px(9.))
                                .text_color(accent())
                                .cursor_pointer()
                                .hover(|s| s.text_color(accent_bright()))
                                .child(icons::REFRESH)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.refresh_disks(window, cx)
                                })),
                        ),
                )
                .when(disks.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(10.))
                            .text_color(faint())
                            .child("Scanning disks…"),
                    )
                })
                .children(disks.iter().take(2).map(|disk| {
                    let used = if disk.total_bytes > 0 {
                        (disk.used_bytes as f64 / disk.total_bytes as f64) as f32
                    } else {
                        0.0
                    };
                    let (_, color) = health(&disk.health);
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .text_size(px(10.))
                                .child(div().text_color(text()).child(format!(
                                    "{} {}",
                                    disk.mount,
                                    disk_kind_label(disk.kind)
                                )))
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_color(faint())
                                        .child(format!("{} free", bytes(disk.free_bytes))),
                                ),
                        )
                        .child(progress_bar(used, color, 4.))
                }))
                .when(count > 2, |el| {
                    el.child(div().text_size(px(9.)).text_color(faint()).child(format!(
                        "+{} more volume{}",
                        count - 2,
                        if count - 2 == 1 { "" } else { "s" }
                    )))
                })
                .child(div().flex_1()),
        )
    }

    /// Bottom shortcut tiles that jump to the other sections.
    fn quick_actions(&self, cx: &mut Context<Self>) -> Div {
        let actions = [
            (
                icons::TRASH,
                "Clean junk files",
                "Free up space in one pass",
                View::Cleaner,
            ),
            (
                icons::PLAY,
                "Review startup apps",
                "See what launches with Windows",
                View::Startup,
            ),
            (
                icons::REPAIR,
                "Trim Windows features",
                "Disable telemetry and extras",
                View::Debloat,
            ),
            (
                icons::HISTORY,
                "Open audit log",
                "Every privileged action, recorded",
                View::Audit,
            ),
        ];
        card_grid(
            actions
                .into_iter()
                .map(|(glyph, title, hint, view)| {
                    div()
                        .id(SharedString::from(format!("quick-{title}")))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .px(px(12.))
                        .py(px(10.))
                        .rounded(px(RADIUS_LG))
                        .bg(surface())
                        .border_1()
                        .border_color(border())
                        .cursor_pointer()
                        .hover(|s| s.bg(surface_2()).border_color(border_strong()))
                        .child(icon_badge(glyph, accent(), 28.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(title),
                                )
                                .child(div().text_size(px(9.5)).text_color(faint()).child(hint)),
                        )
                        .child(
                            div()
                                .font_family(FONT_ICONS)
                                .text_size(px(9.))
                                .text_color(faint())
                                .child(icons::CHEVRON_RIGHT),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.set_view(view, cx)))
                })
                .collect(),
            2,
        )
    }

    fn performance_panel(&self, snapshot: SystemSnapshot) -> Div {
        let samples = self.cpu_history.len();
        let cpu_values = self.cpu_history.clone();
        let mem_values = self.mem_history.clone();
        let cpu_now = snapshot.cpu.usage_percent;
        let mem_now = snapshot.memory.usage_percent;

        panel(
            div()
                .p(px(14.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(section_title("Performance"))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(legend_dot(accent(), format!("CPU {cpu_now:.0}%")))
                                .child(legend_dot(cyan(), format!("RAM {mem_now:.0}%"))),
                        ),
                )
                .child(
                    gpui::canvas(
                        move |bounds, _, _| bounds,
                        move |bounds, _, window, _| {
                            // Horizontal grid lines at 0/25/50/75/100 %.
                            for quarter in 0..=4 {
                                let y =
                                    bounds.origin.y + bounds.size.height * (quarter as f32 / 4.0);
                                window.paint_quad(fill(
                                    Bounds::new(
                                        point(bounds.origin.x, y),
                                        size(bounds.size.width, px(1.)),
                                    ),
                                    with_alpha(border(), 0.55),
                                ));
                            }
                            paint_series(&mut *window, &bounds, &cpu_values, accent(), 1.6);
                            paint_series(&mut *window, &bounds, &mem_values, cyan(), 1.2);
                        },
                    )
                    .h(px(CHART_HEIGHT))
                    .w_full(),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(10.))
                        .text_color(faint())
                        .child(format!(
                            "{samples} samples · 1 Hz · ↓ {} ↑ {}",
                            rate(snapshot.network.rx_bytes_per_sec),
                            rate(snapshot.network.tx_bytes_per_sec)
                        ))
                        .child(format!("Uptime {}", uptime_text(snapshot.uptime_seconds))),
                ),
        )
    }

    fn cleaner(&mut self, cx: &mut Context<Self>) -> Div {
        let targets = [
            core_model::CleanTarget::UserTemp,
            core_model::CleanTarget::WindowsTemp,
            core_model::CleanTarget::Prefetch,
            core_model::CleanTarget::RecycleBin,
        ];
        let data_dir = self.services.read(cx).data_dir.clone();
        let rows: Vec<Div> = targets
            .into_iter()
            .map(|target| {
                let label = target.label();
                let description = clean_target_description(target);
                let admin = target.requires_admin();
                let preview_target = target;
                let preview_label = label;
                let clean_target = target;
                let clean_label = label;
                let clean_dir = data_dir.clone();
                panel(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(7.))
                        .p(px(13.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(icon_badge(icons::TRASH, accent(), 28.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(label),
                                )
                                .when(admin, |el| el.child(badge("Admin", warn()))),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(muted())
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(description),
                        )
                        .child(div().flex_1())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(8.))
                                .child(action_button(
                                    SharedString::from(format!("preview-{label}")),
                                    "Preview",
                                    move |this, cx| {
                                        let plan = maintenance::clean_plan(
                                            &this.services.read(cx).cleaner,
                                            preview_target,
                                        );
                                        let text = format!(
                                            "{}: {} files, {} planned",
                                            preview_label,
                                            plan.files.len(),
                                            bytes(plan.total_bytes)
                                        );
                                        this.set_status(text, cx);
                                    },
                                    cx,
                                ))
                                .child(action_button_primary(
                                    SharedString::from(format!("clean-{label}")),
                                    "Clean",
                                    move |this, cx| {
                                        let plan = maintenance::clean_plan(
                                            &this.services.read(cx).cleaner,
                                            clean_target,
                                        );
                                        let result = {
                                            let services = this.services.read(cx);
                                            maintenance::clean_execute(
                                                &clean_dir,
                                                &services.cleaner,
                                                &services.audit,
                                                plan.plan_id,
                                            )
                                        };
                                        let text = match result {
                                            Ok(report) => format!(
                                                "{clean_label}: freed {}",
                                                bytes(report.freed_bytes)
                                            ),
                                            Err(error) => format!("{clean_label}: {error}"),
                                        };
                                        this.set_status(text, cx);
                                    },
                                    cx,
                                )),
                        ),
                )
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(info_banner(
                "Previews are dry runs; cleaned files are quarantined and restorable for 30 days.",
                warn(),
            ))
            .child(card_grid(rows, 3))
    }

    fn startup(&mut self, _cx: &mut Context<Self>) -> Div {
        let entries = core_system::StartupManager::new()
            .list()
            .unwrap_or_default();
        let count = entries.len();
        panel(
            div()
                .flex()
                .flex_col()
                .child(list_header("Startup entries", count))
                .when(entries.is_empty(), |el| {
                    el.child(empty_state(
                        icons::PLAY,
                        "No startup entries found",
                        "Nothing registers to launch with Windows.",
                    ))
                })
                .children(entries.into_iter().map(|entry| {
                    let location = match entry.location {
                        core_model::StartupLocation::CurrentUserRun => "HKCU Run",
                        core_model::StartupLocation::MachineRun => "HKLM Run",
                        core_model::StartupLocation::UserStartupFolder => "Startup folder",
                    };
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .px(px(14.))
                        .py(px(9.))
                        .border_b_1()
                        .border_color(border())
                        .child(icon_badge(
                            icons::PLAY,
                            if entry.enabled { good() } else { faint() },
                            28.,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .min_w_0()
                                .flex_1()
                                .child(div().text_size(px(12.)).child(entry.name.clone()))
                                .child(
                                    div()
                                        .font_family(FONT_MONO)
                                        .text_size(px(10.))
                                        .text_color(faint())
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(entry.command.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .flex_shrink_0()
                                .child(badge(location, muted()))
                                .child(badge(
                                    if entry.enabled { "Enabled" } else { "Disabled" },
                                    if entry.enabled { good() } else { faint() },
                                )),
                        )
                })),
        )
    }

    fn debloat(&mut self, cx: &mut Context<Self>) -> Div {
        let query = self.query.to_lowercase();
        let selected = self.selected_tweaks.clone();
        let category_filter = self.category_filter.clone();

        let mut categories: Vec<SharedString> = Vec::new();
        for item in &self.debloat_items {
            let category = SharedString::from(item.category.clone());
            if !categories.contains(&category) {
                categories.push(category);
            }
        }

        let items: Vec<DebloatItem> = self
            .debloat_items
            .iter()
            .filter(|item| {
                let matches_query = query.is_empty()
                    || item.name.to_lowercase().contains(&query)
                    || item.description.to_lowercase().contains(&query);
                let matches_category = category_filter
                    .as_ref()
                    .is_none_or(|filter| &item.category == filter.as_ref());
                matches_query && matches_category
            })
            .cloned()
            .collect();
        let shown = items.len();
        let count = selected.len();
        let data_dir = self.services.read(cx).data_dir.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .size_full()
            .min_h_0()
            // Toolbar: search, hint and category chips.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .w(px(280.))
                            .px(px(10.))
                            .rounded(px(RADIUS_SM))
                            .bg(surface_2())
                            .border_1()
                            .border_color(border_strong())
                            .child(
                                div()
                                    .font_family(FONT_ICONS)
                                    .text_size(px(10.))
                                    .text_color(faint())
                                    .child(icons::SEARCH),
                            )
                            .child(div().flex_1().min_w_0().child(self.search.clone())),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(faint())
                            .child("Per-user only · originals are backed up before every change"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .flex_wrap()
                    .child(
                        div()
                            .id("category-all")
                            .px(px(9.))
                            .py(px(3.))
                            .rounded(px(999.))
                            .border_1()
                            .border_color(if category_filter.is_none() {
                                accent()
                            } else {
                                border()
                            })
                            .when(category_filter.is_none(), |el| {
                                el.bg(with_alpha(accent(), 0.15)).text_color(accent())
                            })
                            .when(category_filter.is_some(), |el| {
                                el.text_color(muted()).hover(|s| s.bg(surface_2()))
                            })
                            .text_size(px(10.))
                            .cursor_pointer()
                            .child("All")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.category_filter = None;
                                cx.notify();
                            })),
                    )
                    .children(categories.into_iter().map(|category| {
                        let active = category_filter.as_ref() == Some(&category);
                        let toggled = category.clone();
                        div()
                            .id(SharedString::from(format!("category-{category}")))
                            .px(px(9.))
                            .py(px(3.))
                            .rounded(px(999.))
                            .border_1()
                            .border_color(if active { accent() } else { border() })
                            .when(active, |el| {
                                el.bg(with_alpha(accent(), 0.15)).text_color(accent())
                            })
                            .when(!active, |el| {
                                el.text_color(muted()).hover(|s| s.bg(surface_2()))
                            })
                            .text_size(px(10.))
                            .cursor_pointer()
                            .child(category)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.category_filter =
                                    if this.category_filter.as_ref() == Some(&toggled) {
                                        None
                                    } else {
                                        Some(toggled.clone())
                                    };
                                cx.notify();
                            }))
                    })),
            )
            // Tweak list.
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .rounded(px(RADIUS))
                    .bg(surface())
                    .border_1()
                    .border_color(border())
                    .overflow_hidden()
                    .child(
                        div()
                            .id("debloat-list")
                            .flex()
                            .flex_col()
                            .size_full()
                            .overflow_y_scroll()
                            .when(items.is_empty(), |el| {
                                el.child(empty_state(
                                    icons::SEARCH,
                                    "No tweaks match",
                                    "Try a different search or category.",
                                ))
                            })
                            .children(items.into_iter().map(|item| {
                                let id = SharedString::from(item.id.clone());
                                let checked = selected.contains(&id);
                                let name = item.name.clone();
                                let description = item.description.clone();
                                let category = item.category.clone();
                                let toggle_id = id.clone();
                                div()
                                    .id(SharedString::from(format!("tweak-{}", item.id)))
                                    .flex()
                                    .items_start()
                                    .gap(px(10.))
                                    .px(px(14.))
                                    .py(px(9.))
                                    .border_b_1()
                                    .border_color(border())
                                    .cursor_pointer()
                                    .hover(|s| s.bg(surface_2()))
                                    .child(
                                        div()
                                            .mt(px(1.))
                                            .flex_shrink_0()
                                            .size(px(15.))
                                            .rounded(px(4.))
                                            .border_1()
                                            .border_color(if checked {
                                                accent()
                                            } else {
                                                border_strong()
                                            })
                                            .when(checked, |el| el.bg(accent()))
                                            .text_size(px(9.))
                                            .text_color(white())
                                            .font_family(FONT_ICONS)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(if checked { icons::CHECK } else { "" }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.))
                                                    .child(div().text_size(px(12.)).child(name))
                                                    .child(badge(category, accent())),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(10.5))
                                                    .text_color(muted())
                                                    .child(description),
                                            ),
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_tweak(toggle_id.clone(), cx)
                                    }))
                            })),
                    ),
            )
            // Sticky action bar.
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(muted())
                                    .child(format!("{count} selected · {shown} shown")),
                            )
                            .when(count > 0, |el| {
                                el.child(
                                    div()
                                        .id("clear-tweaks")
                                        .text_size(px(11.))
                                        .text_color(accent())
                                        .cursor_pointer()
                                        .hover(|s| s.text_color(accent_bright()))
                                        .child("Clear")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.selected_tweaks.clear();
                                            cx.notify();
                                        })),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id("apply-tweaks")
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .px(px(14.))
                            .py(px(6.))
                            .rounded(px(RADIUS_SM))
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .when(count == 0, |el| el.bg(surface_2()).text_color(faint()))
                            .when(count > 0, |el| {
                                el.bg(accent())
                                    .text_color(white())
                                    .cursor_pointer()
                                    .hover(|s| s.bg(accent_bright()))
                            })
                            .child(format!(
                                "Apply {count} change{}",
                                if count == 1 { "" } else { "s" }
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.selected_tweaks.is_empty() {
                                    return;
                                }
                                let ids: Vec<String> =
                                    this.selected_tweaks.iter().map(|s| s.to_string()).collect();
                                let result = {
                                    let services = this.services.read(cx);
                                    debloat::debloat_plan(&services.debloat, ids).and_then(|plan| {
                                        debloat::debloat_apply(
                                            &data_dir,
                                            &services.debloat,
                                            &services.audit,
                                            plan.plan_id,
                                        )
                                    })
                                };
                                let text = match result {
                                    Ok(report) => {
                                        format!("Applied {} tweaks", report.applied_count)
                                    }
                                    Err(error) => error,
                                };
                                this.set_status(text, cx);
                            })),
                    ),
            )
    }

    fn updater(&mut self, cx: &mut Context<Self>) -> Div {
        let services = self.services.read(cx);
        let status = updater::updater_status(&services.updater);
        let signing = updater::updater_signing_configured();
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .max_w(px(720.))
            .child(panel(
                div()
                    .p(px(16.))
                    .flex()
                    .items_start()
                    .gap(px(14.))
                    .child(icon_badge(icons::SYNC, accent(), 34.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(format!(
                                                "Version {}",
                                                env!("CARGO_PKG_VERSION")
                                            )),
                                    )
                                    .child(badge(
                                        if signing {
                                            "Signed builds"
                                        } else {
                                            "Signing not configured"
                                        },
                                        if signing { good() } else { warn() },
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(muted())
                                    .child(status.detail),
                            ),
                    ),
            ))
            .child(info_banner(
                "Downloads and installation stay disabled until signed release assets are available; a check never installs anything by itself.",
                muted(),
            ))
    }

    fn audit(&mut self, cx: &mut Context<Self>) -> Div {
        let entries = if self.audit_entries.is_empty() {
            self.services.read(cx).audit.recent(200)
        } else {
            self.audit_entries.clone()
        };
        let count = entries.len();
        panel(
            div()
                .flex()
                .flex_col()
                .child(list_header("Recent actions", count))
                .when(entries.is_empty(), |el| {
                    el.child(empty_state(
                        icons::HISTORY,
                        "No audit entries yet",
                        "Privileged actions appear here as they happen.",
                    ))
                })
                .children(entries.into_iter().map(|entry| {
                    let (label, color) = outcome_style(&entry.outcome);
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .px(px(14.))
                        .py(px(8.))
                        .border_b_1()
                        .border_color(border())
                        .child(
                            div()
                                .w(px(128.))
                                .flex_shrink_0()
                                .font_family(FONT_MONO)
                                .text_size(px(10.))
                                .text_color(faint())
                                .child(format_time_ms(entry.at_ms)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .min_w_0()
                                .flex_1()
                                .child(div().text_size(px(12.)).child(entry.operation.clone()))
                                .child(
                                    div()
                                        .font_family(FONT_MONO)
                                        .text_size(px(10.))
                                        .text_color(muted())
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(entry.phase.clone()),
                                ),
                        )
                        .child(badge(label, color))
                })),
        )
    }

    fn settings(&mut self, cx: &mut Context<Self>) -> Div {
        let settings = self.services.read(cx).settings.get();
        let data_dir = self.services.read(cx).data_dir.display().to_string();
        let config_dir = crate::config_dir().display().to_string();
        let general = panel(
            div()
                .p(px(14.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(section_title("General"))
                .child(toggle_row(
                    "Start with Windows",
                    "Launch the utility when you sign in",
                    settings.start_with_windows,
                    move |this, cx| {
                        let enabled = !this.services.read(cx).settings.get().start_with_windows;
                        this.apply_settings(
                            crate::settings::SettingsPatch {
                                start_with_windows: Some(enabled),
                                ..Default::default()
                            },
                            cx,
                        );
                    },
                    cx,
                ))
                .child(toggle_row(
                    "Start minimized",
                    "Open quietly instead of showing the window",
                    settings.start_minimized,
                    move |this, cx| {
                        let enabled = !this.services.read(cx).settings.get().start_minimized;
                        this.apply_settings(
                            crate::settings::SettingsPatch {
                                start_minimized: Some(enabled),
                                ..Default::default()
                            },
                            cx,
                        );
                    },
                    cx,
                ))
                .child(toggle_row(
                    "Reduce motion",
                    "Disable non-essential animations",
                    settings.reduce_motion,
                    move |this, cx| {
                        let enabled = !this.services.read(cx).settings.get().reduce_motion;
                        this.apply_settings(
                            crate::settings::SettingsPatch {
                                reduce_motion: Some(enabled),
                                ..Default::default()
                            },
                            cx,
                        );
                    },
                    cx,
                )),
        );
        let appearance = panel(
            div()
                .p(px(14.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(section_title("Appearance"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .child(div().text_size(px(12.)).child("Theme"))
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(muted())
                                        .child("The dark palette is the only theme shipped today"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(div().size(px(14.)).rounded(px(7.)).bg(accent()))
                                .child(badge(settings.theme.to_uppercase(), accent())),
                        ),
                ),
        );
        let data = panel(
            div()
                .p(px(14.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(section_title("Data"))
                .child(path_row("Application data", data_dir))
                .child(path_row("Settings file", config_dir)),
        );
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(card_grid(vec![general, appearance, data], 3))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .text_size(px(10.))
                    .text_color(faint())
                    .child(format!("Metrics every {} ms", settings.metrics_interval_ms))
                    .child("·")
                    .child(format!("Log level {}", settings.log_level)),
            )
    }
}

impl Focusable for UtilityApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for UtilityApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = self.view;
        let body = match view {
            View::Dashboard => self.dashboard(window, cx),
            View::Cleaner => self.cleaner(cx),
            View::Startup => self.startup(cx),
            View::Debloat => self.debloat(cx),
            View::Updater => self.updater(cx),
            View::Audit => self.audit(cx),
            View::Settings => self.settings(cx),
        };

        // Content backdrop: a faint violet glow rising from the bottom edge.
        let content = div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .px(px(18.))
            .pb(px(12.))
            .bg(gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(with_alpha(violet(), 0.0), 0.0),
                gpui::linear_color_stop(with_alpha(violet(), 0.08), 1.0),
            ));
        let content = if view == View::Debloat {
            content.child(body)
        } else {
            content.child(
                div()
                    .id("view-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .child(body),
            )
        };

        // The dashboard carries its own greeting header.
        let mut column = div().flex().flex_col().flex_1().min_w_0().min_h_0();
        if view != View::Dashboard {
            column = column.child(self.content_header());
        }
        column = column.child(content).child(self.status_bar(cx));

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme::bg())
            .text_color(text())
            .font_family(FONT_UI)
            .text_size(px(12.))
            .track_focus(&self.focus_handle)
            .child(self.titlebar(window))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar(cx))
                    .child(column),
            )
            .into_any_element()
    }
}

// -- Components ------------------------------------------------------------

/// A card surface.
fn panel(content: Div) -> Div {
    content
        .rounded(px(RADIUS_LG))
        .bg(surface())
        .border_1()
        .border_color(border())
}

/// Lays cards out in rows of `per_row`, padding the last row with spacers so
/// cards keep their width instead of stretching across the whole page.
fn card_grid<E: IntoElement>(cards: Vec<E>, per_row: usize) -> Div {
    let per_row = per_row.max(1);
    let mut grid = div().flex().flex_col().gap(px(10.));
    let mut row = div().flex().gap(px(10.));
    let mut in_row = 0;
    for card in cards {
        row = row.child(div().flex_1().min_w_0().child(card));
        in_row += 1;
        if in_row == per_row {
            grid = grid.child(row);
            row = div().flex().gap(px(10.));
            in_row = 0;
        }
    }
    if in_row > 0 {
        for _ in in_row..per_row {
            row = row.child(div().flex_1());
        }
        grid = grid.child(row);
    }
    grid
}

/// A panel heading.
fn section_title(text: &str) -> Div {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.to_owned())
}

/// Header row for list panels: title + count pill.
fn list_header(title: &str, count: usize) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(14.))
        .py(px(10.))
        .border_b_1()
        .border_color(border())
        .child(section_title(title))
        .child(badge(count.to_string(), accent()))
}

/// A small tinted pill.
fn badge(label: impl Into<SharedString>, color: Rgba) -> Div {
    div()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(999.))
        .bg(with_alpha(color, 0.14))
        .text_color(color)
        .text_size(px(9.5))
        .font_weight(FontWeight::MEDIUM)
        .child(label.into())
}

/// A round icon badge.
fn icon_badge(glyph: &'static str, color: Rgba, diameter: f32) -> Div {
    div()
        .flex_shrink_0()
        .size(px(diameter))
        .rounded(px(diameter / 2.))
        .bg(with_alpha(color, 0.14))
        .flex()
        .items_center()
        .justify_center()
        .font_family(FONT_ICONS)
        .text_size(px(diameter * 0.38))
        .text_color(color)
        .child(glyph)
}

/// Card heading with a small icon.
fn card_header(glyph: &'static str, title: &str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(7.))
        .child(
            div()
                .font_family(FONT_ICONS)
                .text_size(px(11.))
                .text_color(muted())
                .child(glyph),
        )
        .child(
            div()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .child(title.to_owned()),
        )
}

/// Center readout laid over a gauge: big value, unit and caption.
fn gauge_overlay(value: &str, unit: &str, caption: &str) -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_end()
        .pb(px(2.))
        .child(
            div()
                .flex()
                .items_end()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(26.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(value.to_owned()),
                )
                .child(
                    div()
                        .pb(px(4.))
                        .text_size(px(11.))
                        .text_color(muted())
                        .child(unit.to_owned()),
                ),
        )
        .child(
            div()
                .text_size(px(9.5))
                .text_color(faint())
                .child(caption.to_owned()),
        )
}

/// Semicircle made of tick marks, colored from `from` to `to`.
fn semicircle_gauge(from: Rgba, to: Rgba, ticks: usize) -> impl IntoElement {
    gpui::canvas(
        move |bounds, _, _| bounds,
        move |bounds, _, window, _| paint_semicircle_gauge(&mut *window, &bounds, from, to, ticks),
    )
}

fn paint_semicircle_gauge(
    window: &mut Window,
    bounds: &Bounds<Pixels>,
    from: Rgba,
    to: Rgba,
    ticks: usize,
) {
    use std::f32::consts::PI;

    if ticks < 2 {
        return;
    }
    let radius = (bounds.size.width * 0.5).min(bounds.size.height) - px(10.);
    if radius <= px(0.) {
        return;
    }
    let center = point(
        bounds.origin.x + bounds.size.width * 0.5,
        bounds.origin.y + bounds.size.height - px(6.),
    );

    // Soft glow under the arc.
    let mut glow = gpui::PathBuilder::fill();
    glow.move_to(center);
    let steps = 32;
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let angle = PI + t * PI;
        glow.line_to(point(
            center.x + angle.cos() * radius,
            center.y + angle.sin() * radius,
        ));
    }
    glow.close();
    if let Ok(path) = glow.build() {
        window.paint_path(path, with_alpha(lerp_color(from, to, 0.5), 0.05));
    }

    // Tick marks.
    for index in 0..ticks {
        let t = index as f32 / (ticks - 1) as f32;
        let angle = PI + t * PI;
        let inner = radius - px(7.);
        let mut tick = gpui::PathBuilder::stroke(px(2.));
        tick.move_to(point(
            center.x + angle.cos() * inner,
            center.y + angle.sin() * inner,
        ));
        tick.line_to(point(
            center.x + angle.cos() * radius,
            center.y + angle.sin() * radius,
        ));
        if let Ok(path) = tick.build() {
            window.paint_path(path, lerp_color(from, to, t));
        }
    }
}

/// Linear interpolation between two colors.
fn lerp_color(from: Rgba, to: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0., 1.);
    Rgba {
        r: from.r + (to.r - from.r) * t,
        g: from.g + (to.g - from.g) * t,
        b: from.b + (to.b - from.b) * t,
        a: from.a + (to.a - from.a) * t,
    }
}

/// Multi-stop gradient for the health thermometer (0 = bottom, 1 = top).
fn health_gradient(t: f32) -> Rgba {
    let stops: [(f32, Rgba); 6] = [
        (0.0, rgb(0xe25842)),
        (0.22, rgb(0xe8a33d)),
        (0.45, rgb(0xe5d84a)),
        (0.65, rgb(0x4fd1a1)),
        (0.85, rgb(0x3fb6c9)),
        (1.0, rgb(0x4f7cf0)),
    ];
    let t = t.clamp(0., 1.);
    for pair in stops.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let local = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0. };
            return lerp_color(c0, c1, local);
        }
    }
    stops[stops.len() - 1].1
}

/// Overall health verdict from temperatures, memory pressure and disk health.
fn health_score(snapshot: &SystemSnapshot, disks: &[DiskInfo]) -> (u32, &'static str, Rgba) {
    let mut score: i32 = 100;
    if let Some(temp) = snapshot.cpu.temperature_c.value() {
        if *temp > 85. {
            score -= 20;
        } else if *temp > 75. {
            score -= 10;
        }
    }
    for disk in disks {
        match &disk.health {
            core_model::DiskHealth::Critical { .. } => score -= 40,
            core_model::DiskHealth::Warning { .. } => score -= 15,
            core_model::DiskHealth::Unknown { .. } => score -= 5,
            core_model::DiskHealth::Good => {}
        }
    }
    if snapshot.memory.usage_percent > 90. {
        score -= 10;
    }
    let score = score.clamp(0, 100) as u32;
    let (label, color) = if score >= 85 {
        ("Good", good())
    } else if score >= 60 {
        ("Attention", warn())
    } else {
        ("Critical", bad())
    };
    (score, label, color)
}

/// A colored dot with a caption, used in chart legends.
fn legend_dot(color: Rgba, label: String) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(div().size(px(6.)).rounded(px(3.)).bg(color))
        .child(div().text_size(px(10.)).text_color(muted()).child(label))
}

/// A rounded progress track filled to `fraction`.
fn progress_bar(fraction: f32, color: Rgba, height: f32) -> Div {
    div()
        .h(px(height))
        .w_full()
        .rounded(px(height / 2.))
        .bg(surface_2())
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(fraction.clamp(0., 1.)))
                .rounded(px(height / 2.))
                .bg(color),
        )
}

/// A tinted informational banner.
fn info_banner(message: &str, color: Rgba) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(RADIUS))
        .bg(with_alpha(color, 0.08))
        .border_1()
        .border_color(with_alpha(color, 0.35))
        .text_size(px(10.5))
        .text_color(color)
        .child(
            div()
                .font_family(FONT_ICONS)
                .text_size(px(10.))
                .child(icons::INFO),
        )
        .child(message.to_owned())
}

/// Centered empty-state block.
fn empty_state(glyph: &'static str, title: &str, hint: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .py(px(34.))
        .child(icon_badge(glyph, muted(), 32.))
        .child(div().text_size(px(12.)).child(title.to_owned()))
        .child(
            div()
                .text_size(px(10.5))
                .text_color(faint())
                .child(hint.to_owned()),
        )
}

/// A navigation entry in the rail.
fn nav_item(view: View, active: bool, cx: &mut Context<UtilityApp>) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("nav-{}", view.label())))
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(10.))
        .py(px(7.))
        .rounded(px(RADIUS_SM))
        .text_size(px(12.))
        .text_color(muted())
        .cursor_pointer()
        .when(active, |el| {
            el.bg(with_alpha(accent(), 0.15)).text_color(accent())
        })
        .when(!active, |el| {
            el.hover(|s| s.bg(surface_2()).text_color(text()))
        })
        .child(
            div()
                .w(px(16.))
                .flex()
                .justify_center()
                .font_family(FONT_ICONS)
                .text_size(px(12.))
                .child(view.glyph()),
        )
        .child(view.label())
        .on_click(cx.listener(move |this, _, _, cx| this.set_view(view, cx)))
}

/// One window-control button (minimize / maximize / close).
fn window_button(glyph: &'static str, area: WindowControlArea, danger: bool) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("window-control-{area:?}")))
        .flex()
        .items_center()
        .justify_center()
        .w(px(46.))
        .h_full()
        .font_family(FONT_ICONS)
        .text_size(px(10.))
        .text_color(muted())
        .when(danger, |el| el.hover(|s| s.bg(bad()).text_color(white())))
        .when(!danger, |el| {
            el.hover(|s| s.bg(surface_2()).text_color(text()))
        })
        .active(|s| s.bg(surface_3()))
        .window_control_area(area)
        .child(glyph)
}

/// A labelled switch row; clicking it runs `action`.
fn toggle_row(
    title: &str,
    description: &str,
    checked: bool,
    action: impl Fn(&mut UtilityApp, &mut Context<UtilityApp>) + 'static,
    cx: &mut Context<UtilityApp>,
) -> Stateful<Div> {
    div()
        .flex()
        .justify_between()
        .items_center()
        .gap(px(12.))
        .id(SharedString::from(format!("toggle-{title}")))
        .px(px(10.))
        .py(px(8.))
        .rounded(px(RADIUS_SM))
        .cursor_pointer()
        .hover(|s| s.bg(surface_2()))
        .on_click(cx.listener(move |this, _, _, cx| action(this, cx)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(div().text_size(px(12.)).child(title.to_owned()))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(faint())
                        .child(description.to_owned()),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .w(px(36.))
                .h(px(20.))
                .rounded(px(10.))
                .bg(if checked { accent() } else { surface_3() })
                .flex()
                .items_center()
                .px(px(3.))
                .when(checked, |el| el.justify_end())
                .when(!checked, |el| el.justify_start())
                .child(div().size(px(14.)).rounded(px(7.)).bg(if checked {
                    white()
                } else {
                    muted()
                })),
        )
}

/// Small secondary button. The click handler receives the app context.
fn action_button(
    id: SharedString,
    label: &str,
    action: impl Fn(&mut UtilityApp, &mut Context<UtilityApp>) + 'static,
    cx: &mut Context<UtilityApp>,
) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(11.))
        .py(px(4.))
        .rounded(px(RADIUS_SM))
        .bg(surface_2())
        .border_1()
        .border_color(border_strong())
        .text_size(px(10.5))
        .text_color(text())
        .cursor_pointer()
        .hover(|s| s.bg(surface_3()))
        .active(|s| s.bg(surface()))
        .child(label.to_owned())
        .on_click(cx.listener(move |this, _, _, cx| action(this, cx)))
}

/// Accent-filled primary button.
fn action_button_primary(
    id: SharedString,
    label: &str,
    action: impl Fn(&mut UtilityApp, &mut Context<UtilityApp>) + 'static,
    cx: &mut Context<UtilityApp>,
) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(11.))
        .py(px(4.))
        .rounded(px(RADIUS_SM))
        .bg(accent())
        .text_color(white())
        .text_size(px(10.5))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|s| s.bg(accent_bright()))
        .active(|s| s.bg(accent()))
        .child(label.to_owned())
        .on_click(cx.listener(move |this, _, _, cx| action(this, cx)))
}

/// A label above a monospace path.
fn path_row(label: &str, path: String) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(1.))
        .child(
            div()
                .text_size(px(9.5))
                .text_color(faint())
                .child(label.to_owned()),
        )
        .child(
            div()
                .font_family(FONT_MONO)
                .text_size(px(10.))
                .text_color(muted())
                .whitespace_nowrap()
                .text_ellipsis()
                .child(path),
        )
}

/// Paints a filled area chart for `values` (0-100 scale) inside `bounds`.
fn paint_series(
    window: &mut Window,
    bounds: &Bounds<Pixels>,
    values: &[f32],
    color: Rgba,
    stroke_width: f32,
) {
    let count = values.len();
    if count < 2 {
        return;
    }
    let step = bounds.size.width * (1.0 / (count - 1) as f32);
    let x = |index: usize| bounds.origin.x + step * index as f32;
    let y =
        |value: f32| bounds.origin.y + bounds.size.height * (1.0 - (value.clamp(0., 100.) / 100.));

    // Soft filled area under the line.
    let mut area = gpui::PathBuilder::fill();
    area.move_to(point(x(0), y(values[0])));
    for (index, value) in values.iter().enumerate().skip(1) {
        area.line_to(point(x(index), y(*value)));
    }
    area.line_to(point(x(count - 1), bounds.origin.y + bounds.size.height));
    area.line_to(point(x(0), bounds.origin.y + bounds.size.height));
    area.close();
    if let Ok(path) = area.build() {
        window.paint_path(path, with_alpha(color, 0.12));
    }

    // The line itself.
    let mut line = gpui::PathBuilder::stroke(px(stroke_width));
    line.move_to(point(x(0), y(values[0])));
    for (index, value) in values.iter().enumerate().skip(1) {
        line.line_to(point(x(index), y(*value)));
    }
    if let Ok(path) = line.build() {
        window.paint_path(path, color);
    }
}

// -- Formatting ------------------------------------------------------------

fn clean_target_description(target: core_model::CleanTarget) -> &'static str {
    use core_model::CleanTarget;
    match target {
        CleanTarget::UserTemp => "Temporary files left behind by your apps (%TEMP%)",
        CleanTarget::WindowsTemp => "System-wide temporary files under Windows\\Temp",
        CleanTarget::Prefetch => "Launch caches - Windows rebuilds them on demand",
        CleanTarget::RecycleBin => "Files you deleted that still take up space",
    }
}

fn disk_kind_label(kind: core_model::DiskKind) -> &'static str {
    use core_model::DiskKind;
    match kind {
        DiskKind::Ssd => "SSD",
        DiskKind::Hdd => "HDD",
        DiskKind::Removable => "USB",
        DiskKind::Unknown => "Disk",
    }
}

fn outcome_style(outcome: &core_model::AuditOutcome) -> (&'static str, Rgba) {
    use core_model::AuditOutcome;
    match outcome {
        AuditOutcome::Success => ("Success", good()),
        AuditOutcome::Failure => ("Failure", bad()),
        AuditOutcome::Cancelled => ("Cancelled", muted()),
        AuditOutcome::Denied => ("Denied", warn()),
    }
}

fn health(health: &core_model::DiskHealth) -> (&'static str, Rgba) {
    use core_model::DiskHealth;
    match health {
        DiskHealth::Good => ("Healthy", good()),
        DiskHealth::Warning { .. } => ("Warning", warn()),
        DiskHealth::Critical { .. } => ("Critical", bad()),
        DiskHealth::Unknown { .. } => ("Unknown", muted()),
    }
}

fn metric_text<T>(metric: &core_model::Metric<T>, format: impl Fn(&T) -> String) -> String {
    match metric {
        core_model::Metric::Available { value } => format(value),
        core_model::Metric::Unavailable { .. } => "—".to_owned(),
    }
}

fn bytes(value: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = value as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

fn rate(bytes_per_sec: u64) -> String {
    format!("{}/s", bytes(bytes_per_sec))
}

fn uptime_text(total_seconds: u64) -> String {
    let days = total_seconds / 86_400;
    let hours = (total_seconds % 86_400) / 3_600;
    let minutes = (total_seconds % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

/// Formats a Unix-millisecond timestamp as `YYYY-MM-DD HH:MM:SS` (UTC).
fn format_time_ms(ms: i64) -> String {
    let seconds = ms.div_euclid(1_000);
    let days = seconds.div_euclid(86_400);
    let remainder = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        remainder / 3_600,
        (remainder % 3_600) / 60,
        remainder % 60
    )
}

/// Converts days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}
