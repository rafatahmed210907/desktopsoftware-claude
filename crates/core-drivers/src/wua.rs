// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Windows Update Agent (WUA): driver offers, download and install.
//!
//! WUA objects are COM objects bound to the thread that created them, so a
//! single worker thread owns the session and the `IUpdate` objects from the
//! last search. Callers talk to it through [`WuaClient`], which is `Send`
//! and cheap to clone.
//!
//! Search is read-only and works for standard users; download and install
//! need administrator rights (checked by the caller before installing).

use std::sync::mpsc::{self, Sender};

use serde::{Deserialize, Serialize};

use crate::DriverOffer;

/// Result of installing one driver.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    pub update_id: String,
    pub title: String,
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallOutcome {
    pub results: Vec<InstallResult>,
    pub reboot_required: bool,
}

/// Progress callback: (index, total, message).
pub type Progress = Box<dyn Fn(usize, usize, &str) + Send>;

enum Request {
    Search(Sender<Result<Vec<DriverOffer>, String>>),
    Install {
        ids: Vec<String>,
        progress: Progress,
        reply: Sender<Result<InstallOutcome, String>>,
    },
}

/// Handle to the WUA worker thread.
#[derive(Clone)]
pub struct WuaClient {
    tx: Sender<Request>,
}

impl Default for WuaClient {
    fn default() -> Self {
        Self::start()
    }
}

impl WuaClient {
    /// Starts the worker thread.
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel::<Request>();
        std::thread::Builder::new()
            .name("wua-worker".into())
            .spawn(move || {
                let mut worker = imp::Worker::new();
                for request in rx {
                    match request {
                        Request::Search(reply) => {
                            let _ = reply.send(worker.search());
                        }
                        Request::Install {
                            ids,
                            progress,
                            reply,
                        } => {
                            let _ = reply.send(worker.install(&ids, &progress));
                        }
                    }
                }
            })
            .expect("spawn wua worker");
        Self { tx }
    }

    /// Searches Windows Update for driver updates (30 s to a few minutes).
    pub fn search(&self) -> Result<Vec<DriverOffer>, String> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(Request::Search(reply))
            .map_err(|_| "The Windows Update worker stopped.".to_owned())?;
        rx.recv()
            .map_err(|_| "The Windows Update worker stopped.".to_owned())?
    }

    /// Downloads and installs the given offers one by one.
    pub fn install(&self, ids: Vec<String>, progress: Progress) -> Result<InstallOutcome, String> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(Request::Install {
                ids,
                progress,
                reply,
            })
            .map_err(|_| "The Windows Update worker stopped.".to_owned())?;
        rx.recv()
            .map_err(|_| "The Windows Update worker stopped.".to_owned())?
    }
}

/// Converts an OLE automation date (days since 1899-12-30) to `YYYY-MM-DD`.
pub fn ole_date(days: f64) -> Option<String> {
    if !days.is_finite() || days < 1.0 {
        return None;
    }
    // Days from 1970-01-01, then the civil-from-days algorithm.
    let z = days.floor() as i64 - 25_569 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

/// Pulls a version like `32.0.15.6094` out of an update title.
pub fn version_from_title(title: &str) -> Option<String> {
    title
        .split(|c: char| c.is_whitespace() || c == '(' || c == ')' || c == ',')
        .rev()
        .find(|token| {
            token.contains('.')
                && token.split('.').count() >= 2
                && token
                    .split('.')
                    .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        })
        .map(str::to_owned)
}

#[cfg(windows)]
mod imp {
    use std::collections::HashMap;

    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::System::UpdateAgent::{
        IUpdate, IUpdateCollection, IUpdateSession, IWindowsDriverUpdate, UpdateCollection,
        UpdateSession, orcSucceeded, orcSucceededWithErrors,
    };
    use windows::core::{BSTR, Interface};

    use super::{InstallOutcome, InstallResult, Progress, ole_date, version_from_title};
    use crate::DriverOffer;

    const CLIENT_ID: &str = "Windows All-in-One Utility";
    const CRITERIA: &str = "IsInstalled=0 and Type='Driver' and IsHidden=0";

    pub struct Worker {
        session: Option<IUpdateSession>,
        cache: HashMap<String, IUpdate>,
    }

    impl Worker {
        pub fn new() -> Self {
            // MTA: WUA's asynchronous internals don't need a message pump.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            Self {
                session: None,
                cache: HashMap::new(),
            }
        }

        fn session(&mut self) -> Result<IUpdateSession, String> {
            if let Some(session) = &self.session {
                return Ok(session.clone());
            }
            let session: IUpdateSession =
                unsafe { CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER) }
                    .map_err(|error| format!("Windows Update is unavailable: {error}"))?;
            unsafe {
                let _ = session.SetClientApplicationID(&BSTR::from(CLIENT_ID));
            }
            self.session = Some(session.clone());
            Ok(session)
        }

        pub fn search(&mut self) -> Result<Vec<DriverOffer>, String> {
            let session = self.session()?;
            let updates = unsafe {
                let searcher = session
                    .CreateUpdateSearcher()
                    .map_err(|error| format!("Could not start the search: {error}"))?;
                let result = searcher.Search(&BSTR::from(CRITERIA)).map_err(|error| {
                    format!(
                        "Windows Update search failed ({error}). Check the internet connection."
                    )
                })?;
                result.Updates().map_err(|error| error.to_string())?
            };
            self.cache.clear();
            let count = unsafe { updates.Count() }.unwrap_or(0);
            let mut offers = Vec::new();
            for index in 0..count {
                let Ok(update) = (unsafe { updates.get_Item(index) }) else {
                    continue;
                };
                if let Some(offer) = to_offer(&update) {
                    self.cache.insert(offer.update_id.clone(), update);
                    offers.push(offer);
                }
            }
            Ok(offers)
        }

        pub fn install(
            &mut self,
            ids: &[String],
            progress: &Progress,
        ) -> Result<InstallOutcome, String> {
            if ids.iter().any(|id| !self.cache.contains_key(id)) {
                progress(0, ids.len(), "Refreshing the list of driver updates");
                self.search()?;
            }
            let session = self.session()?;
            let mut results = Vec::new();
            let mut reboot_required = false;
            for (index, id) in ids.iter().enumerate() {
                let Some(update) = self.cache.get(id).cloned() else {
                    results.push(InstallResult {
                        update_id: id.clone(),
                        title: id.clone(),
                        ok: false,
                        message: "This update is no longer offered.".into(),
                    });
                    continue;
                };
                let title = unsafe { update.Title() }
                    .map(|t| t.to_string())
                    .unwrap_or_default();
                progress(index, ids.len(), &format!("Downloading {title}"));
                match install_one(&session, &update, || {
                    progress(index, ids.len(), &format!("Installing {title}"))
                }) {
                    Ok(reboot) => {
                        reboot_required |= reboot;
                        results.push(InstallResult {
                            update_id: id.clone(),
                            title,
                            ok: true,
                            message: if reboot {
                                "Installed. Restart to finish.".into()
                            } else {
                                "Installed.".into()
                            },
                        });
                        self.cache.remove(id);
                    }
                    Err(message) => results.push(InstallResult {
                        update_id: id.clone(),
                        title,
                        ok: false,
                        message,
                    }),
                }
            }
            progress(ids.len(), ids.len(), "Done");
            Ok(InstallOutcome {
                results,
                reboot_required,
            })
        }
    }

    fn install_one(
        session: &IUpdateSession,
        update: &IUpdate,
        installing: impl Fn(),
    ) -> Result<bool, String> {
        unsafe {
            let collection: IUpdateCollection =
                CoCreateInstance(&UpdateCollection, None, CLSCTX_INPROC_SERVER)
                    .map_err(|error| error.to_string())?;
            if !update
                .EulaAccepted()
                .map(|value| value.as_bool())
                .unwrap_or(true)
            {
                update.AcceptEula().map_err(|error| error.to_string())?;
            }
            collection.Add(update).map_err(|error| error.to_string())?;

            let downloader = session
                .CreateUpdateDownloader()
                .map_err(|error| error.to_string())?;
            downloader
                .SetUpdates(&collection)
                .map_err(|error| error.to_string())?;
            let downloaded = downloader
                .Download()
                .map_err(|error| format!("Download failed: {error}"))?;
            let code = downloaded.ResultCode().map_err(|error| error.to_string())?;
            if code != orcSucceeded && code != orcSucceededWithErrors {
                return Err(format!("Download failed (result {}).", code.0));
            }

            installing();
            let installer = session
                .CreateUpdateInstaller()
                .map_err(|error| error.to_string())?;
            installer
                .SetUpdates(&collection)
                .map_err(|error| error.to_string())?;
            let installed = installer.Install().map_err(|error| {
                format!("Install failed: {error}. Administrator rights are required.")
            })?;
            let code = installed.ResultCode().map_err(|error| error.to_string())?;
            if code != orcSucceeded && code != orcSucceededWithErrors {
                let hresult = installed.HResult().unwrap_or(0);
                return Err(format!(
                    "Install failed (result {}, 0x{hresult:08X}).",
                    code.0
                ));
            }
            Ok(installed
                .RebootRequired()
                .map(|value| value.as_bool())
                .unwrap_or(false))
        }
    }

    fn to_offer(update: &IUpdate) -> Option<DriverOffer> {
        unsafe {
            let driver: IWindowsDriverUpdate = update.cast().ok()?;
            let update_id = update.Identity().ok()?.UpdateID().ok()?.to_string();
            let title = update.Title().map(|t| t.to_string()).unwrap_or_default();
            let size = update
                .MaxDownloadSize()
                .ok()
                .map(|decimal| decimal.Anonymous2.Lo64);
            Some(DriverOffer {
                version: version_from_title(&title),
                update_id,
                provider: driver
                    .DriverProvider()
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                manufacturer: driver
                    .DriverManufacturer()
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                model: driver
                    .DriverModel()
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                hardware_id: driver
                    .DriverHardwareID()
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                class: driver
                    .DriverClass()
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                date: driver.DriverVerDate().ok().and_then(ole_date),
                size_bytes: size.filter(|bytes| *bytes > 0),
                description: update
                    .Description()
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                title,
            })
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{InstallOutcome, Progress};
    use crate::DriverOffer;

    pub struct Worker;

    impl Worker {
        pub fn new() -> Self {
            Self
        }
        pub fn search(&mut self) -> Result<Vec<DriverOffer>, String> {
            Err("Windows Update is only available on Windows.".into())
        }
        pub fn install(
            &mut self,
            _ids: &[String],
            _progress: &Progress,
        ) -> Result<InstallOutcome, String> {
            Err("Windows Update is only available on Windows.".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_ole_dates() {
        assert_eq!(ole_date(45_000.0).as_deref(), Some("2023-03-15"));
        assert_eq!(ole_date(0.0), None);
    }

    #[test]
    fn finds_versions_in_titles() {
        assert_eq!(
            version_from_title("NVIDIA - Display - 32.0.15.6094").as_deref(),
            Some("32.0.15.6094")
        );
        assert_eq!(
            version_from_title("Intel - System - 10/3/2016 12:00:00 AM - 10.1.1.38"),
            Some("10.1.1.38".into())
        );
        assert_eq!(version_from_title("No version here"), None);
    }
}
