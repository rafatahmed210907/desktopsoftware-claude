// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Root GPUI entity: the app shell (sidebar, header, views).

use std::collections::HashSet;

use core_model::{AuditEntry, DebloatItem, DiskInfo, SystemSnapshot};
use gpui::{
    App, Context, Div, Entity, FocusHandle, Focusable, Global, IntoElement, ParentElement, Render,
    SharedString, Stateful, Styled, Window, div, prelude::*, px,
};

use core_metrics::providers::DiskProvider as _;

use super::input::{self, TextField};
use super::theme::{self, *};
use crate::Services;
use crate::ipc::{debloat, maintenance, updater};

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
            View::Dashboard => "▦",
            View::Cleaner => "✦",
            View::Startup => "⇱",
            View::Debloat => "⚙",
            View::Updater => "↻",
            View::Audit => "☰",
            View::Settings => "⚒",
        }
    }
}

const VIEWS: [View; 7] = [
    View::Dashboard,
    View::Cleaner,
    View::Startup,
    View::Debloat,
    View::Updater,
    View::Audit,
    View::Settings,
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
    audit_entries: Vec<AuditEntry>,
    status: SharedString,
    focus_handle: FocusHandle,
    latest: Option<SystemSnapshot>,
    /// Rolling CPU usage percentages for the line chart.
    cpu_history: Vec<f32>,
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
                if this.cpu_history.len() > 300 {
                    this.cpu_history.remove(0);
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
            audit_entries: Vec::new(),
            status: SharedString::default(),
            focus_handle: cx.focus_handle(),
            latest: None,
            cpu_history: Vec::new(),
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

    // -- Layout ------------------------------------------------------------

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.view;
        div()
            .flex()
            .flex_col()
            .w(px(196.))
            .h_full()
            .p(px(12.))
            .gap(px(4.))
            .bg(surface())
            .border_r_1()
            .border_color(border())
            .child(
                div()
                    .px(px(8.))
                    .py(px(10.))
                    .mb(px(8.))
                    .text_size(px(15.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(accent())
                    .child("All-in-One"),
            )
            .children(VIEWS.iter().map(move |view| {
                let view = *view;
                let active = view == current;
                div()
                    .id(SharedString::from(format!("nav-{}", view.label())))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(RADIUS))
                    .text_size(px(13.))
                    .when(active, |el| {
                        el.bg(theme::accent_soft(0.16)).text_color(accent())
                    })
                    .when(!active, |el| {
                        el.text_color(muted()).hover(|s| s.bg(surface_2()))
                    })
                    .cursor_pointer()
                    .child(view.glyph())
                    .child(view.label())
                    .on_click(cx.listener(move |this, _, _, cx| this.set_view(view, cx)))
            }))
    }

    fn header(&self) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(44.))
            .px(px(20.))
            .border_b_1()
            .border_color(border())
            .text_size(px(12.))
            .text_color(muted())
            .child(
                div()
                    .text_color(text())
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child("Windows All-in-One Utility"),
            )
            .child(div().flex().gap(px(16.)).child(if self.status.is_empty() {
                local_time()
            } else {
                self.status.to_string()
            }))
    }

    // -- Views -------------------------------------------------------------

    fn dashboard(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(snapshot) = self.latest.clone() else {
            return panel(
                div()
                    .p(px(32.))
                    .text_color(muted())
                    .child("Waiting for the first sample…"),
            );
        };
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .child(kpi(
                        "CPU",
                        format!("{:.0}%", snapshot.cpu.usage_percent),
                        format!(
                            "{} cores · temp {}",
                            snapshot.cpu.cores,
                            metric_text(&snapshot.cpu.temperature_c, |v| format!("{v:.0}°C"))
                        ),
                    ))
                    .child(kpi(
                        "Memory",
                        format!("{:.0}%", snapshot.memory.usage_percent),
                        format!(
                            "{} MB of {} MB",
                            snapshot.memory.used_mb, snapshot.memory.total_mb
                        ),
                    ))
                    .child(kpi(
                        "GPU",
                        metric_text(&snapshot.gpu.usage_percent, |v| format!("{v:.0}%")),
                        snapshot.gpu.name.clone(),
                    ))
                    .child(kpi(
                        "Network",
                        format!("{:.0} ↓", snapshot.network.rx_bytes_per_sec),
                        format!("{:.0} ↑", snapshot.network.tx_bytes_per_sec),
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .items_start()
                    .child(
                        div()
                            .flex_1()
                            .child(self.performance_panel(snapshot.clone())),
                    )
                    .child(div().w(px(320.)).child(self.disks_panel(cx))),
            )
    }

    fn performance_panel(&self, snapshot: SystemSnapshot) -> Div {
        let height = 64.0;
        let width = 600.0;
        let samples = self.cpu_history.len();
        let points: Vec<gpui::Point<gpui::Pixels>> = self
            .cpu_history
            .iter()
            .enumerate()
            .map(|(i, value)| {
                let x = i as f32 / samples.max(2) as f32 * width;
                let y = height - (value.clamp(0., 100.) / 100.) * height;
                gpui::point(px(x), px(y))
            })
            .collect();
        let _ = &snapshot;
        panel(
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(section_title("CPU usage"))
                .child(
                    gpui::canvas(
                        move |bounds, _, _| bounds,
                        move |bounds, _, window, _| {
                            if points.len() < 2 {
                                return;
                            }
                            let scale_x = bounds.size.width / px(width);
                            let y_origin = bounds.origin.y + px(height);
                            let mut path = gpui::PathBuilder::stroke(px(2.));
                            for (i, p) in points.iter().enumerate() {
                                let x = bounds.origin.x + p.x * scale_x;
                                let y = y_origin - p.y;
                                if i == 0 {
                                    path.move_to(gpui::point(x, y));
                                } else {
                                    path.line_to(gpui::point(x, y));
                                }
                            }
                            if let Ok(path) = path.build() {
                                window.paint_path(path, accent());
                            }
                        },
                    )
                    .h(px(height + 8.))
                    .w_full(),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(muted())
                        .child(format!("{samples} samples · 1 Hz")),
                ),
        )
    }

    fn disks_panel(&mut self, cx: &mut Context<Self>) -> Div {
        let disks = self.disks.clone();
        let rows = disks.iter().map(|disk| {
            let (label, color) = health(&disk.health);
            let used = if disk.total_bytes > 0 {
                (disk.used_bytes as f64 / disk.total_bytes as f64) as f32
            } else {
                0.0
            };
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(13.))
                        .child(div().child(format!("{}  {}", disk.mount, disk.file_system)))
                        .child(div().text_color(color).child(label)),
                )
                .child(
                    div()
                        .h(px(6.))
                        .w_full()
                        .rounded(px(3.))
                        .bg(surface_2())
                        .child(
                            div()
                                .h_full()
                                .w(gpui::relative(used))
                                .rounded(px(3.))
                                .bg(color),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(11.))
                        .text_color(muted())
                        .child(disk.name.clone())
                        .child(format!(
                            "{} free / {}",
                            bytes(disk.free_bytes),
                            bytes(disk.total_bytes)
                        )),
                )
        });
        panel(
            div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .child(section_title("Disks"))
                        .child(
                            div()
                                .id("refresh-disks")
                                .text_size(px(11.))
                                .text_color(accent())
                                .cursor_pointer()
                                .child("Refresh")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.refresh_disks(window, cx)
                                })),
                        ),
                )
                .when(disks.is_empty(), |el| {
                    el.child(
                        div()
                            .text_color(muted())
                            .text_size(px(12.))
                            .child("No disks reported."),
                    )
                })
                .children(rows),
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
                let label = format!("{target:?}");
                let preview_target = target;
                let preview_label = label.clone();
                let clean_target = target;
                let clean_label = label.clone();
                let clean_dir = data_dir.clone();
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(16.))
                    .py(px(12.))
                    .rounded(px(RADIUS))
                    .bg(surface())
                    .border_1()
                    .border_color(border())
                    .child(div().text_size(px(13.)).child(label))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(action_button(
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
                    )
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(info(
                "Previews are dry runs; cleaned files are quarantined and restorable for 30 days.",
                warn(),
            ))
            .children(rows)
    }

    fn startup(&mut self, _cx: &mut Context<Self>) -> Div {
        let entries = core_system::StartupManager::new()
            .list()
            .unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(section_title("Startup entries"))
            .when(entries.is_empty(), |el| {
                el.child(div().text_color(muted()).child("No startup entries found."))
            })
            .children(entries.into_iter().map(|entry| {
                panel(
                    div()
                        .flex()
                        .justify_between()
                        .px(px(14.))
                        .py(px(10.))
                        .text_size(px(13.))
                        .child(entry.name.clone())
                        .child(if entry.enabled { "enabled" } else { "disabled" }),
                )
            }))
    }

    fn debloat(&mut self, cx: &mut Context<Self>) -> Div {
        let query = self.query.to_lowercase();
        let selected = self.selected_tweaks.clone();
        let items: Vec<DebloatItem> = self
            .debloat_items
            .iter()
            .filter(|item| {
                query.is_empty()
                    || item.name.to_lowercase().contains(&query)
                    || item.description.to_lowercase().contains(&query)
            })
            .cloned()
            .collect();
        let count = selected.len();
        let data_dir = self.services.read(cx).data_dir.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .w(px(260.))
                            .px(px(10.))
                            .rounded(px(RADIUS))
                            .bg(surface_2())
                            .border_1()
                            .border_color(border())
                            .child(self.search.clone()),
                    )
                    .child(
                        div().text_size(px(11.)).text_color(muted()).child(
                            "Per-user only · original values are backed up before every change",
                        ),
                    )
                    .child(
                        div()
                            .id("review-tweaks")
                            .ml_auto()
                            .px(px(14.))
                            .py(px(7.))
                            .rounded(px(RADIUS))
                            .bg(if count == 0 { surface_2() } else { accent() })
                            .text_color(if count == 0 { muted() } else { bg() })
                            .text_size(px(13.))
                            .cursor_pointer()
                            .child(format!(
                                "Apply {count} change{}",
                                if count == 1 { "" } else { "s" }
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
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
            .children(items.into_iter().map(|item| {
                let id = SharedString::from(item.id.clone());
                let checked = selected.contains(&id);
                let name = item.name.clone();
                let description = item.description.clone();
                let category = item.category.clone();
                div()
                    .id(SharedString::from(format!("tweak-{}", item.id)))
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .px(px(14.))
                    .py(px(10.))
                    .border_b_1()
                    .border_color(border())
                    .cursor_pointer()
                    .child(
                        div()
                            .mt(px(2.))
                            .size(px(14.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(if checked { accent() } else { border() })
                            .when(checked, |el| el.bg(accent()))
                            .text_size(px(10.))
                            .text_color(bg())
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(if checked { "✓" } else { "" }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .text_size(px(13.))
                                    .child(name)
                                    .child(
                                        div()
                                            .px(px(6.))
                                            .rounded(px(4.))
                                            .bg(surface_2())
                                            .text_size(px(10.))
                                            .text_color(muted())
                                            .child(category),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(muted())
                                    .child(description),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_tweak(id.clone(), cx)))
            }))
    }

    fn updater(&mut self, _cx: &mut Context<Self>) -> Div {
        let services = self.services.read(_cx);
        let status = updater::updater_status(&services.updater);
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(section_title("Updates"))
            .child(panel(
                div().p(px(16.)).text_size(px(13.)).child(status.detail),
            ))
            .child(div().text_size(px(11.)).text_color(muted()).child(format!(
                "Signed builds: {}",
                if updater::updater_signing_configured() {
                    "configured"
                } else {
                    "not configured"
                }
            )))
    }

    fn audit(&mut self, cx: &mut Context<Self>) -> Div {
        let entries = if self.audit_entries.is_empty() {
            self.services.read(cx).audit.recent(200)
        } else {
            self.audit_entries.clone()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(section_title("Recent actions"))
            .when(entries.is_empty(), |el| {
                el.child(div().text_color(muted()).child("No audit entries yet."))
            })
            .children(entries.into_iter().map(|entry| {
                div()
                    .flex()
                    .justify_between()
                    .px(px(10.))
                    .py(px(6.))
                    .border_b_1()
                    .border_color(border())
                    .text_size(px(12.))
                    .child(format!("{} · {}", entry.operation, entry.phase))
                    .child(
                        div()
                            .text_color(muted())
                            .child(outcome_label(&entry.outcome).to_string()),
                    )
            }))
    }

    fn settings(&mut self, cx: &mut Context<Self>) -> Div {
        let settings = self.services.read(cx).settings.get();
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(panel(
                div()
                    .p(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(section_title("Preferences"))
                    .child(toggle_row(
                        "Start with Windows",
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
                        "Reduce motion",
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
            ))
            .child(div().text_size(px(11.)).text_color(muted()).child(format!(
                "Theme: {} · metrics every {} ms",
                settings.theme, settings.metrics_interval_ms
            )))
    }
}

impl Focusable for UtilityApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for UtilityApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = self.view;
        let body = match view {
            View::Dashboard => self.dashboard(cx).into_any_element(),
            View::Cleaner => self.cleaner(cx).into_any_element(),
            View::Startup => self.startup(cx).into_any_element(),
            View::Debloat => self.debloat(cx).into_any_element(),
            View::Updater => self.updater(cx).into_any_element(),
            View::Audit => self.audit(cx).into_any_element(),
            View::Settings => self.settings(cx).into_any_element(),
        };

        let root = div()
            .flex()
            .size_full()
            .bg(bg())
            .text_color(text())
            .font_family("Segoe UI")
            .track_focus(&self.focus_handle);
        root.child(self.sidebar(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .h_full()
                    .overflow_hidden()
                    .child(self.header())
                    .child(div().flex_1().p(px(20.)).overflow_hidden().child(body)),
            )
            .into_any_element()
    }
}

// -- Small helpers ---------------------------------------------------------

fn panel(content: Div) -> Div {
    content
        .rounded(px(14.))
        .bg(surface())
        .border_1()
        .border_color(border())
}

fn section_title(text: &str) -> Div {
    div()
        .text_size(px(13.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(text.to_owned())
}

fn kpi(label: &str, primary: String, hint: String) -> Div {
    panel(
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(16.))
            .flex_1()
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(muted())
                    .child(label.to_owned()),
            )
            .child(
                div()
                    .text_size(px(24.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(primary),
            )
            .child(div().text_size(px(11.)).text_color(muted()).child(hint)),
    )
}

fn info(text: &str, color: gpui::Rgba) -> Div {
    div()
        .px(px(12.))
        .py(px(8.))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(color)
        .text_size(px(12.))
        .text_color(color)
        .child(text.to_owned())
}

/// A labelled switch row; clicking it runs `action`.
fn toggle_row(
    label: &str,
    checked: bool,
    action: impl Fn(&mut UtilityApp, &mut Context<UtilityApp>) + 'static,
    cx: &mut Context<UtilityApp>,
) -> Stateful<Div> {
    div()
        .flex()
        .justify_between()
        .items_center()
        .id(SharedString::from(format!("toggle-{label}")))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| action(this, cx)))
        .child(div().text_size(px(13.)).child(label.to_owned()))
        .child(
            div()
                .w(px(38.))
                .h(px(20.))
                .rounded(px(10.))
                .bg(if checked { accent() } else { surface_2() })
                .border_1()
                .border_color(if checked { accent() } else { border() })
                .flex()
                .items_center()
                .px(px(2.))
                .justify_end()
                .child(div().size(px(14.)).rounded(px(7.)).bg(if checked {
                    bg()
                } else {
                    muted()
                })),
        )
}

/// Small secondary button. The click handler receives the app context.
fn action_button(
    label: &str,
    action: impl Fn(&mut UtilityApp, &mut Context<UtilityApp>) + 'static,
    cx: &mut Context<UtilityApp>,
) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("btn-{label}")))
        .px(px(12.))
        .py(px(5.))
        .rounded(px(8.))
        .border_1()
        .border_color(border())
        .text_size(px(12.))
        .cursor_pointer()
        .hover(|s| s.bg(surface_2()))
        .child(label.to_owned())
        .on_click(cx.listener(move |this, _, _, cx| action(this, cx)))
}

/// Accent-filled primary button.
fn action_button_primary(
    label: &str,
    action: impl Fn(&mut UtilityApp, &mut Context<UtilityApp>) + 'static,
    cx: &mut Context<UtilityApp>,
) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("btn-primary-{label}")))
        .px(px(12.))
        .py(px(5.))
        .rounded(px(8.))
        .bg(accent())
        .text_color(bg())
        .text_size(px(12.))
        .cursor_pointer()
        .child(label.to_owned())
        .on_click(cx.listener(move |this, _, _, cx| action(this, cx)))
}

fn outcome_label(outcome: &core_model::AuditOutcome) -> &'static str {
    use core_model::AuditOutcome;
    match outcome {
        AuditOutcome::Success => "success",
        AuditOutcome::Failure => "failure",
        AuditOutcome::Cancelled => "cancelled",
        AuditOutcome::Denied => "denied",
    }
}

fn health(health: &core_model::DiskHealth) -> (&'static str, gpui::Rgba) {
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

fn local_time() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let h = (secs / 3600) % 24;
    let m = (secs / 60) % 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02} UTC")
}
