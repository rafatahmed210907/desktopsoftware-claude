// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Long-running work as observable jobs.
//!
//! A command that may take more than a moment wraps its work in a
//! [`JobHandle`]: the frontend gets `job://progress` while it runs and one
//! `job://done` when it ends (feeding toasts and the notification center,
//! with an optional undo). If the window is not focused at the end, a
//! Windows toast is shown too, when the user allows it.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::settings::SettingsStore;

/// Event carrying [`JobProgress`] (matches the frontend constant).
pub const JOB_PROGRESS_EVENT: &str = "job://progress";
/// Event carrying [`JobDone`] (matches the frontend constant).
pub const JOB_DONE_EVENT: &str = "job://done";

/// Hands out job ids; managed as Tauri state.
#[derive(Debug, Default)]
pub struct Jobs {
    next: AtomicU64,
}

impl Jobs {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts a job and announces it with an indeterminate progress event.
    pub fn begin(
        &self,
        app: &AppHandle,
        kind: &'static str,
        title: impl Into<String>,
    ) -> JobHandle {
        // The history of notifications outlives the app, so a number alone
        // would name jobs of earlier runs, too.
        let id = format!(
            "job-{}-{}",
            std::process::id(),
            core_cleaner::now_ms() + self.next.fetch_add(1, Ordering::Relaxed) as i64
        );
        let handle = JobHandle {
            app: app.clone(),
            id,
            kind,
            title: title.into(),
        };
        handle.progress(None, "Starting…");
        handle
    }
}

/// How the frontend can undo a finished job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JobUndo {
    /// Restore these quarantine entries.
    QuarantineRestore { ids: Vec<String> },
    /// Revert these debloat items from their registry backups.
    DebloatRevert { item_ids: Vec<String> },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobProgress {
    pub id: String,
    pub kind: &'static str,
    pub title: String,
    /// 0-100, or `None` while the amount of work is unknown.
    pub percent: Option<f32>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobDone {
    pub id: String,
    pub kind: &'static str,
    pub title: String,
    pub ok: bool,
    pub summary: String,
    pub undo: Option<JobUndo>,
    pub finished_at_ms: i64,
}

/// One running job. Dropping it without [`JobHandle::finish`] is a bug in
/// the caller; the frontend then times the job out.
#[derive(Debug)]
pub struct JobHandle {
    app: AppHandle,
    id: String,
    kind: &'static str,
    title: String,
}

impl JobHandle {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn progress(&self, percent: Option<f32>, message: impl Into<String>) {
        let payload = JobProgress {
            id: self.id.clone(),
            kind: self.kind,
            title: self.title.clone(),
            percent: percent.map(|p| p.clamp(0.0, 100.0)),
            message: message.into(),
        };
        let _ = self.app.emit(JOB_PROGRESS_EVENT, payload);
    }

    pub fn finish(self, ok: bool, summary: impl Into<String>, undo: Option<JobUndo>) {
        let summary = summary.into();
        let payload = JobDone {
            id: self.id,
            kind: self.kind,
            title: self.title.clone(),
            ok,
            summary: summary.clone(),
            undo,
            finished_at_ms: core_cleaner::now_ms(),
        };
        let _ = self.app.emit(JOB_DONE_EVENT, payload);
        let english = self
            .app
            .try_state::<SettingsStore>()
            .is_none_or(|store| matches!(store.get().language.as_str(), "" | "en"));
        // Otherwise the page translates it first (`job_notify`).
        if english || self.app.get_webview_window("main").is_none() {
            notify_if_backgrounded(&self.app, &self.title, &summary);
        }
    }
}

/// Shows a Windows toast when the user is looking at something else.
pub fn notify_if_backgrounded(app: &AppHandle, title: &str, body: &str) {
    let allowed = app
        .try_state::<SettingsStore>()
        .is_some_and(|store| store.get().desktop_notifications);
    if !allowed {
        return;
    }
    let focused = app
        .get_webview_window("main")
        .is_some_and(|window| window.is_focused().unwrap_or(true));
    if focused {
        return;
    }
    if let Err(error) = crate::toast::show(app, title, body) {
        tracing::debug!(%error, "desktop notification failed");
    }
}

/// Runs blocking work on a worker thread so the UI thread never stalls.
pub async fn blocking<T, F>(work: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| format!("background task failed: {error}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_serializes_with_camel_case_tag_and_fields() {
        let undo = JobUndo::DebloatRevert {
            item_ids: vec!["a".into()],
        };
        let json = serde_json::to_string(&undo).unwrap();
        assert_eq!(json, r#"{"kind":"debloatRevert","itemIds":["a"]}"#);
        let restore = JobUndo::QuarantineRestore { ids: vec![] };
        assert_eq!(
            serde_json::to_string(&restore).unwrap(),
            r#"{"kind":"quarantineRestore","ids":[]}"#
        );
    }
}
