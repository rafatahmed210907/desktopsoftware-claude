// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Reversible Windows customization with a full catalog.
//!
//! The catalog is generated from Win11Debloat (MIT, see THIRD_PARTY_NOTICES):
//! 92 registry features across 12 categories plus the bundled-app removal
//! list. Every registry value is backed up before it is written, and Revert
//! restores the exact original values - or deletes values again if they did
//! not exist before.
//!
//! Items may touch HKCU, HKLM, HKCR or HKU. Entries that need elevation are
//! marked [`Privilege::Elevated`]; writing them without an elevated process
//! fails with a readable error instead of pretending to succeed.

use std::path::PathBuf;
use std::sync::OnceLock;

use core_model::{
    ChangeKind, DebloatBackup, DebloatItem, DebloatPlan, DebloatReceipt, DebloatReport, Privilege,
    Recommendation, RegistryChange,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DebloatError {
    #[error("unknown debloat item: {0}")]
    Unknown(String),
    #[error("registry access failed: {0}")]
    Registry(String),
    #[error("backup storage failed: {0}")]
    Storage(#[from] std::io::Error),
    #[error("app removal failed: {0}")]
    Appx(String),
}

// -- Catalog ---------------------------------------------------------------

#[derive(Debug, serde::Deserialize)]
struct CatalogFile {
    #[allow(dead_code)]
    source: String,
    features: Vec<CatalogFeature>,
    apps: Vec<CatalogApp>,
}

#[derive(Debug, serde::Deserialize)]
struct CatalogFeature {
    id: String,
    category: String,
    name: String,
    description: String,
    recommendation: Recommendation,
    apply: Vec<CatalogChange>,
    #[serde(default)]
    #[allow(dead_code)]
    undo: Vec<CatalogChange>,
    /// Of the items with the same word only one can be chosen.
    #[serde(default)]
    choice: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct CatalogChange {
    key: String,
    name: String,
    value: String,
}

#[derive(Debug, serde::Deserialize)]
struct CatalogApp {
    id: String,
    category: String,
    name: String,
    description: String,
    recommendation: Recommendation,
    package: String,
}

/// Ported Win11Debloat catalog, embedded at compile time.
const CATALOG_JSON: &str = include_str!("../data/win11debloat.json");
/// This app's own additions: more registry tweaks, services and tasks.
const EXTRAS_JSON: &str = include_str!("../data/extras.json");
/// Readable names and descriptions for the ported catalog, which only has
/// Win11Debloat's identifiers ("DisableTelemetry", package family names).
const LABELS_JSON: &str = include_str!("../data/labels.json");
/// Curated one-click selections (reversible items only).
const PRESETS_JSON: &str = include_str!("../data/presets.json");

#[derive(Debug, serde::Deserialize)]
struct ExtrasFile {
    features: Vec<CatalogFeature>,
    tasks: Vec<CatalogTask>,
}

#[derive(Debug, serde::Deserialize)]
struct CatalogTask {
    id: String,
    category: String,
    name: String,
    description: String,
    recommendation: Recommendation,
    tasks: Vec<String>,
}

/// A named one-click selection of catalog items.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatPreset {
    pub id: String,
    pub label: String,
    pub description: String,
    pub item_ids: Vec<String>,
}

#[derive(Debug, serde::Deserialize)]
struct LabelsFile {
    features: std::collections::HashMap<String, FeatureLabel>,
    apps: std::collections::HashMap<String, AppLabel>,
}

#[derive(Debug, serde::Deserialize)]
struct FeatureLabel {
    name: String,
    description: String,
    #[serde(default)]
    choice: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct AppLabel {
    name: String,
    description: String,
    /// Shown as the category: Microsoft extras, Built-in Windows apps, ...
    group: String,
}

fn labels() -> &'static LabelsFile {
    static LABELS: OnceLock<LabelsFile> = OnceLock::new();
    LABELS.get_or_init(|| {
        serde_json::from_str(LABELS_JSON).expect("the embedded labels are valid JSON")
    })
}

fn extras_file() -> &'static ExtrasFile {
    static EXTRAS: OnceLock<ExtrasFile> = OnceLock::new();
    EXTRAS.get_or_init(|| {
        let file =
            serde_json::from_str(EXTRAS_JSON).expect("the embedded extras catalog is valid JSON");
        if on_windows_10() {
            news_of_windows_10(file)
        } else {
            file
        }
    })
}

/// The curated presets (Light, Balanced, Aggressive).
pub fn presets() -> Vec<DebloatPreset> {
    let mut all: Vec<DebloatPreset> =
        serde_json::from_str(PRESETS_JSON).expect("the embedded presets are valid JSON");
    if core_model::STORE {
        presets_for_the_store(&mut all);
    }
    if on_windows_10() {
        without(&mut all, &ONLY_ON_11);
    }
    all
}

/// A selection with something in it that is not there would do nothing at all.
fn presets_for_the_store(presets: &mut [DebloatPreset]) {
    without(presets, &NOT_IN_THE_STORE);
}

fn without(presets: &mut [DebloatPreset], left_out: &[&str]) {
    for preset in presets {
        preset
            .item_ids
            .retain(|id| !left_out.contains(&id.as_str()));
    }
}

/// Parts of Windows 11. On Windows 10 these would turn green and do nothing.
const ONLY_ON_11: [&str; 14] = [
    "w11-disablerecall",
    "w11-disablepaintai",
    "w11-disablenotepadai",
    "w11-disableaisvcautostart",
    "w11-taskbaralignleft",
    "w11-disablesnaplayouts",
    "w11-revertcontextmenu",
    "w11-enableendtask",
    "w11-hidegallery",
    "w11-disablestartrecommended",
    "w11-disablestartwebview2",
    "w11-startallappscategory",
    "w11-startallappsgrid",
    "w11-startallappslist",
];

/// Unknown counts as Windows 11: then nothing is left out.
fn on_windows_10() -> bool {
    static IT_IS: OnceLock<bool> = OnceLock::new();
    *IT_IS.get_or_init(|| {
        core_system::os::windows_build()
            .is_some_and(|build| build < core_system::os::WINDOWS_11_BUILD)
    })
}

/// The board with weather and news has another name and another switch there.
fn news_of_windows_10(mut file: ExtrasFile) -> ExtrasFile {
    if let Some(item) = file
        .features
        .iter_mut()
        .find(|f| f.id == "x-disablewidgets")
    {
        item.name = "Turn off News and interests".to_owned();
        item.description = "Takes the weather and news off the taskbar for all users, after you sign in again. Microsoft offers this for Pro and higher, not for Home.".to_owned();
        item.apply = vec![CatalogChange {
            key: r"HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\Windows Feeds".to_owned(),
            name: "EnableFeeds".to_owned(),
            value: "dword:0".to_owned(),
        }];
    }
    file
}

/// Not in the edition for the Microsoft Store, whose rules allow nothing that
/// weakens the protection of Windows: its encryption and its updates.
const NOT_IN_THE_STORE: [&str; 5] = [
    "w11-disablebitlockerautoencryption",
    "w11-disableupdateasap",
    "w11-preventupdateautoreboot",
    "w11-disabledriverupdates",
    "w11-disabledeliveryoptimization",
];

/// The catalog as that edition has it: without those, and without what the
/// others say to Microsoft Defender.
fn for_the_store(mut file: CatalogFile) -> CatalogFile {
    file.features
        .retain(|feature| !NOT_IN_THE_STORE.contains(&feature.id.as_str()));
    for feature in &mut file.features {
        feature
            .apply
            .retain(|change| !change.key.contains("Windows Defender"));
    }
    file
}

/// Every registry feature: the ported catalog plus this app's extras.
fn all_features() -> impl Iterator<Item = &'static CatalogFeature> {
    catalog_file()
        .features
        .iter()
        .chain(extras_file().features.iter())
}

fn item_for_task(task: &CatalogTask) -> DebloatItem {
    DebloatItem {
        id: task.id.clone(),
        category: task.category.clone(),
        name: task.name.clone(),
        description: task.description.clone(),
        recommendation: task.recommendation,
        // Microsoft's tasks live in the system task folder.
        privilege: Privilege::Elevated,
        kind: ChangeKind::ScheduledTask,
        target: task.tasks.first().cloned().unwrap_or_default(),
        windows11_only: false,
        choice: None,
    }
}

fn catalog_file() -> &'static CatalogFile {
    static CATALOG: OnceLock<CatalogFile> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let file =
            serde_json::from_str(CATALOG_JSON).expect("the embedded debloat catalog is valid JSON");
        if core_model::STORE {
            for_the_store(file)
        } else {
            file
        }
    })
}

/// True when writing this key normally needs an elevated process.
fn needs_admin(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    upper.starts_with("HKEY_LOCAL_MACHINE")
        || upper.starts_with("HKLM")
        || upper.starts_with("HKEY_USERS")
        || upper.starts_with("HKU")
        || upper.starts_with("HKEY_CLASSES_ROOT")
        || upper.starts_with("HKCR")
}

fn item_for_feature(feature: &CatalogFeature) -> DebloatItem {
    let label = labels().features.get(&feature.id);
    DebloatItem {
        id: feature.id.clone(),
        category: feature.category.clone(),
        name: label.map_or(&feature.name, |label| &label.name).clone(),
        description: label
            .map_or(&feature.description, |label| &label.description)
            .clone(),
        recommendation: feature.recommendation,
        privilege: if feature.apply.iter().any(|change| needs_admin(&change.key)) {
            Privilege::Elevated
        } else {
            Privilege::Standard
        },
        kind: ChangeKind::Registry,
        target: feature
            .apply
            .first()
            .map(|change| change.key.clone())
            .unwrap_or_default(),
        windows11_only: false,
        choice: label
            .and_then(|label| label.choice.clone())
            .or_else(|| feature.choice.clone()),
    }
}

fn item_for_app(app: &CatalogApp) -> DebloatItem {
    let label = labels().apps.get(&app.package);
    DebloatItem {
        id: app.id.clone(),
        category: label.map_or(&app.category, |label| &label.group).clone(),
        name: label.map_or(&app.name, |label| &label.name).clone(),
        description: label
            .map_or(&app.description, |label| &label.description)
            .clone(),
        recommendation: app.recommendation,
        privilege: Privilege::Standard,
        kind: ChangeKind::Appx,
        target: app.package.clone(),
        windows11_only: false,
        choice: None,
    }
}

/// What this Windows has. `applied` stays in any case, so that it can be undone.
pub fn catalog_here(applied: &[String]) -> Vec<DebloatItem> {
    let mut items = catalog();
    if on_windows_10() {
        items.retain(|item| !ONLY_ON_11.contains(&item.id.as_str()) || applied.contains(&item.id));
    }
    items
}

/// The whole catalog: registry features plus bundled apps.
pub fn catalog() -> Vec<DebloatItem> {
    let file = catalog_file();
    let mut items: Vec<DebloatItem> = all_features().map(item_for_feature).collect();
    items.extend(extras_file().tasks.iter().map(item_for_task));
    items.extend(file.apps.iter().map(item_for_app));
    items
}

/// Build a plan from explicit item IDs. No defaults, no presets: an empty
/// selection produces an empty plan.
pub fn build_plan(ids: &[String], now_ms: i64) -> Result<DebloatPlan, DebloatError> {
    let file = catalog_file();
    let mut items = Vec::new();
    let mut changes = Vec::new();
    for id in ids {
        if let Some(feature) = all_features().find(|feature| &feature.id == id) {
            items.push(item_for_feature(feature));
            for change in &feature.apply {
                changes.push(RegistryChange {
                    item_id: feature.id.clone(),
                    key: change.key.clone(),
                    value_name: change.name.clone(),
                    value: change.value.clone(),
                });
            }
        } else if let Some(task) = extras_file().tasks.iter().find(|task| &task.id == id) {
            items.push(item_for_task(task));
        } else if let Some(app) = file.apps.iter().find(|app| &app.id == id) {
            items.push(item_for_app(app));
        } else {
            return Err(DebloatError::Unknown(id.clone()));
        }
    }
    Ok(DebloatPlan {
        plan_id: format!("debloat-{now_ms}-{}", items.len()),
        items,
        changes,
        created_at_ms: now_ms,
    })
}

// -- Backup store ----------------------------------------------------------

/// JSON-backed backup store. In production the app layer passes its data dir;
/// keeping this dependency-free makes the safety logic easy to test.
pub struct DebloatBackups {
    dir: PathBuf,
}

impl DebloatBackups {
    pub fn open(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn path(&self) -> PathBuf {
        self.dir.join("debloat-backups.json")
    }

    /// What can be shown. A file that can't be read counts as empty here, so
    /// nothing may be saved on top of this: that is what `load_for_change` is for.
    pub fn load(&self) -> Vec<DebloatBackup> {
        self.load_for_change().unwrap_or_default()
    }

    /// Only a missing file is an empty list. Anything else is an error, or the
    /// next save would throw away every backup there is.
    fn load_for_change(&self) -> Result<Vec<DebloatBackup>, DebloatError> {
        let text = match std::fs::read(self.path()) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        serde_json::from_slice(&text).map_err(|error| {
            DebloatError::Storage(std::io::Error::other(format!(
                "{} is damaged ({error}); rename it to start with new backups",
                self.path().display()
            )))
        })
    }

    fn save(&self, backups: &[DebloatBackup]) -> Result<(), DebloatError> {
        use std::io::Write;
        let temp = self.dir.join("debloat-backups.json.tmp");
        let text = serde_json::to_vec_pretty(backups).map_err(std::io::Error::other)?;
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(&text)?;
        // Or a power cut could leave the new name with nothing behind it.
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, self.path())?;
        Ok(())
    }

    /// Revert one item: every backed-up value is restored in reverse order.
    /// Returns true when something was restored.
    pub fn revert(&self, item_id: &str) -> Result<bool, DebloatError> {
        let _guard = change_lock();
        let mut backups = self.load_for_change()?;
        let mut mine = backups.iter().filter(|backup| backup.item_id == item_id);
        if !mine.all(belongs_to_its_tweak) {
            return Err(DebloatError::Registry(
                "the saved values don't belong to this tweak, so nothing was changed".to_owned(),
            ));
        }
        let mut restored = 0;
        while let Some(index) = backups.iter().rposition(|backup| backup.item_id == item_id) {
            restore(&backups.remove(index)).map_err(DebloatError::Registry)?;
            restored += 1;
        }
        if restored == 0 {
            return Ok(false);
        }
        self.save(&backups)?;
        Ok(true)
    }
}

/// Puts one thing back to how it was.
fn restore(backup: &DebloatBackup) -> Result<(), String> {
    if let Some(task) = backup.key.strip_prefix(TASK_PREFIX) {
        return tasks::set_enabled(task, backup.original.as_deref() != Some("disabled"));
    }
    let key = with_hive(&backup.item_id, &backup.key);
    registry::write_backup(&key, &backup.value_name, backup.original.as_deref())
}

/// Applying and reverting read the file, change it and save it: one at a time.
fn change_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|held| held.into_inner())
}

/// What tweaks changed in older versions and no longer do: tweak, key and value.
/// Whoever applied them then can still take them back. Until 1.6.1.
const FORMERLY: &[(&str, &str, &str)] = &[
    (
        "w11-disabletelemetry",
        r"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\WerSvc",
        "Start",
    ),
    (
        "w11-disabletelemetry",
        r"HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows Defender\Spynet",
        "SubmitSamplesConsent",
    ),
];

/// Any program of the user can change the file with the backups, while this one
/// may run as administrator. Outside of the user's own part of the registry a
/// backup counts only if its tweak really changes that place.
fn belongs_to_its_tweak(backup: &DebloatBackup) -> bool {
    if let Some(path) = backup.key.strip_prefix(TASK_PREFIX) {
        let task = extras_file().tasks.iter();
        return task
            .filter(|task| task.id == backup.item_id)
            .any(|task| task.tasks.iter().any(|own| own.eq_ignore_ascii_case(path)));
    }
    let key = whole_key(&with_hive(&backup.item_id, &backup.key));
    if key.starts_with(r"HKEY_CURRENT_USER\") {
        return true;
    }
    let formerly = FORMERLY.iter().any(|(item, own, name)| {
        *item == backup.item_id
            && key == whole_key(own)
            && name.eq_ignore_ascii_case(&backup.value_name)
    });
    if formerly {
        return true;
    }
    all_features()
        .filter(|feature| feature.id == backup.item_id)
        .flat_map(|feature| &feature.apply)
        .any(|change| {
            let own = whole_key(&change.key);
            if change.value == "deleteKey" {
                // All that was below it was saved as well.
                key == own || key.starts_with(&format!(r"{own}\"))
            } else {
                key == own && change.name.eq_ignore_ascii_case(&backup.value_name)
            }
        })
}

/// A key as it can be compared: in capitals, and its hive by its whole name.
fn whole_key(key: &str) -> String {
    let upper = key.to_uppercase();
    let (hive, rest) = upper.split_once('\\').unwrap_or((&upper, ""));
    let hive = match hive {
        "HKLM" => "HKEY_LOCAL_MACHINE",
        "HKCU" => "HKEY_CURRENT_USER",
        "HKCR" => "HKEY_CLASSES_ROOT",
        "HKU" => "HKEY_USERS",
        other => other,
    };
    format!(r"{hive}\{rest}")
}

/// Backups of whole keys made before 1.5.3 lack the hive. It is the one of the
/// catalog's key that they lie under.
fn with_hive(item_id: &str, key: &str) -> String {
    if key.starts_with("HK") {
        return key.to_owned();
    }
    let lower = key.to_ascii_lowercase();
    all_features()
        .filter(|feature| feature.id == item_id)
        .flat_map(|feature| &feature.apply)
        .filter(|change| change.value == "deleteKey")
        .find_map(|change| {
            let (hive, rest) = change.key.split_once('\\')?;
            lower
                .starts_with(&rest.to_ascii_lowercase())
                .then(|| format!("{hive}\\{key}"))
        })
        .unwrap_or_else(|| key.to_owned())
}

// -- Live state ------------------------------------------------------------

/// Whether a registry value already holds a catalog target. `current` is
/// what `registry::read_raw` returns: `raw:<type>:<hex>` on Windows.
fn value_matches(target: &str, current: Option<&str>) -> bool {
    if target == "delete" {
        return current.is_none();
    }
    let Some(current) = current else {
        return false;
    };
    let Some(raw) = current.strip_prefix("raw:") else {
        // Test store (non-Windows) keeps values as written.
        return current == target;
    };
    let Some((kind, hex)) = raw.split_once(':') else {
        return false;
    };
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .filter_map(|index| u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).ok())
        .collect();
    if let Some(number) = target.strip_prefix("dword:") {
        let Ok(number) = number.parse::<u32>() else {
            return false;
        };
        return kind == "4"
            && bytes.len() >= 4
            && u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) == number;
    }
    if let Some(target_hex) = target.strip_prefix("binary:") {
        return kind == "3" && hex.eq_ignore_ascii_case(target_hex);
    }
    let text = target.strip_prefix("string:").unwrap_or(target);
    if kind != "1" && kind != "2" {
        return false;
    }
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16_lossy(&units) == text
}

/// Catalog items that are already in effect on this PC, whoever applied
/// them: every registry value matches its target, or every scheduled task
/// of the item exists and is disabled. Bundled apps are not included (see
/// [`installed_apps`]).
pub fn in_effect() -> Vec<String> {
    let mut ids: Vec<String> = all_features()
        .filter(|feature| {
            !feature.apply.is_empty()
                && feature.apply.iter().all(|change| {
                    if change.value == "deleteKey" {
                        registry::snapshot_key(&change.key).is_ok_and(|values| values.is_empty())
                    } else {
                        registry::read_raw(&change.key, &change.name)
                            .is_ok_and(|current| value_matches(&change.value, current.as_deref()))
                    }
                })
        })
        .map(|feature| feature.id.clone())
        .collect();
    ids.extend(
        extras_file()
            .tasks
            .iter()
            .filter(|task| {
                let states: Vec<Option<bool>> = task
                    .tasks
                    .iter()
                    .filter_map(|path| tasks::is_enabled(path).ok())
                    .collect();
                states.iter().any(Option::is_some)
                    && states.iter().all(|state| *state != Some(true))
            })
            .map(|task| task.id.clone()),
    );
    ids
}

/// Names of the Appx packages installed for this user, or `None` when they
/// can't be listed.
pub fn installed_apps() -> Option<Vec<String>> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let output = std::process::Command::new(core_system::os::windows_tool("powershell"))
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Get-AppxPackage | ForEach-Object { $_.Name }",
            ])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .output()
            .ok()?;
        output.status.success().then(|| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(|line| line.trim().to_ascii_lowercase())
                .filter(|line| !line.is_empty())
                .collect()
        })
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Whether a catalog app (`target` may list alternatives: "A,B") is
/// installed, matching the way removal does (`Get-AppxPackage -Name 'A*'`).
pub fn app_installed(target: &str, installed: &[String]) -> bool {
    target
        .split(',')
        .map(|name| name.trim().to_ascii_lowercase())
        .filter(|name| !name.is_empty())
        .any(|name| installed.iter().any(|package| package.starts_with(&name)))
}

// -- Apply -----------------------------------------------------------------

/// Apply a plan. Every registry value is backed up before it is overwritten.
pub fn apply(
    plan: &DebloatPlan,
    backups: &DebloatBackups,
    now_ms: i64,
) -> Result<DebloatReport, DebloatError> {
    let _guard = change_lock();
    let mut saved = Saved {
        list: backups.load_for_change()?,
        store: backups,
    };
    let mut receipts = Vec::new();
    for item in &plan.items {
        let before = saved.list.len();
        let result = if item.kind == ChangeKind::Appx {
            remove_app(&item.target).map(|()| "app package removed".to_owned())
        } else if item.kind == ChangeKind::ScheduledTask {
            apply_tasks(item, &mut saved, now_ms)
        } else {
            let changes: Vec<&RegistryChange> = plan
                .changes
                .iter()
                .filter(|change| change.item_id == item.id)
                .collect();
            apply_item(item, &changes, &mut saved, now_ms)
        };
        match result {
            Ok(detail) => receipts.push(DebloatReceipt {
                item_id: item.id.clone(),
                applied: true,
                detail,
            }),
            Err(error) => receipts.push(DebloatReceipt {
                item_id: item.id.clone(),
                applied: false,
                detail: match saved.take_back(before) {
                    Ok(()) => error.to_string(),
                    Err(rest) => format!(
                        "{error}. A part of it is in effect and couldn't be put back ({rest}): use Revert"
                    ),
                },
            }),
        }
    }
    let applied_count = receipts.iter().filter(|receipt| receipt.applied).count();
    let failed_count = receipts.len() - applied_count;
    Ok(DebloatReport {
        plan_id: plan.plan_id.clone(),
        receipts,
        applied_count,
        failed_count,
    })
}

/// The backups while a plan is applied. They are on the disk before the change
/// they are for: removing apps takes minutes, and a PC can go off any time.
struct Saved<'a> {
    list: Vec<DebloatBackup>,
    store: &'a DebloatBackups,
}

impl Saved<'_> {
    fn add(&mut self, backups: Vec<DebloatBackup>) -> Result<(), DebloatError> {
        if backups.is_empty() {
            return Ok(());
        }
        let before = self.list.len();
        self.list.extend(backups);
        self.store
            .save(&self.list)
            .inspect_err(|_| self.list.truncate(before))
    }

    /// Half a tweak is none: puts back what one that failed has changed so far,
    /// which are the backups from `start` on. Those that can't be stay for Revert.
    fn take_back(&mut self, start: usize) -> Result<(), String> {
        let count = self.list.len();
        let result = self.list[start..].iter().rev().try_for_each(restore);
        if result.is_ok() && count > start {
            self.forget(count - start);
        }
        result
    }

    /// The change didn't happen, so there is nothing to take back.
    fn forget(&mut self, count: usize) {
        self.list.truncate(self.list.len() - count);
        let _ = self.store.save(&self.list);
    }
}

fn apply_item(
    item: &DebloatItem,
    changes: &[&RegistryChange],
    saved: &mut Saved,
    now_ms: i64,
) -> Result<String, DebloatError> {
    if changes.is_empty() {
        return Err(DebloatError::Unknown(item.id.clone()));
    }
    let mut applied = 0usize;
    for (index, change) in changes.iter().enumerate() {
        if change.value == "deleteKey" {
            // Snapshot every value below the key before deleting it.
            let snapshot = registry::snapshot_key(&change.key).map_err(DebloatError::Registry)?;
            let backups: Vec<DebloatBackup> = snapshot
                .iter()
                .cloned()
                .enumerate()
                .map(|(offset, (key, value_name, original))| DebloatBackup {
                    id: format!("{}-{now_ms}-{index}-{offset}", item.id),
                    item_id: item.id.clone(),
                    applied_at_ms: now_ms,
                    key,
                    value_name,
                    original,
                })
                .collect();
            let count = backups.len();
            saved.add(backups)?;
            if let Err(error) = registry::delete_key(&change.key) {
                // Part of it may be gone already; then the backup stays.
                if registry::snapshot_key(&change.key).is_ok_and(|now| now == snapshot) {
                    saved.forget(count);
                }
                return Err(DebloatError::Registry(error));
            }
            applied += 1;
            continue;
        }
        let original =
            registry::read_raw(&change.key, &change.value_name).map_err(DebloatError::Registry)?;
        saved.add(vec![DebloatBackup {
            id: format!("{}-{now_ms}-{index}", item.id),
            item_id: item.id.clone(),
            applied_at_ms: now_ms,
            key: change.key.clone(),
            value_name: change.value_name.clone(),
            original,
        }])?;
        if let Err(error) = registry::write(&change.key, &change.value_name, &change.value) {
            saved.forget(1);
            return Err(DebloatError::Registry(error));
        }
        applied += 1;
    }
    Ok(format!("{applied} registry value(s) updated"))
}

/// Stands for a key without values in a backup.
const EMPTY_KEY: &str = "emptykey";

/// Backup key prefix marking a scheduled-task backup.
const TASK_PREFIX: &str = "TASK:";

fn apply_tasks(item: &DebloatItem, saved: &mut Saved, now_ms: i64) -> Result<String, DebloatError> {
    let task = extras_file()
        .tasks
        .iter()
        .find(|task| task.id == item.id)
        .ok_or_else(|| DebloatError::Unknown(item.id.clone()))?;
    let mut disabled = 0;
    let mut missing = 0;
    for (index, path) in task.tasks.iter().enumerate() {
        let Some(enabled) = tasks::is_enabled(path).map_err(DebloatError::Registry)? else {
            // Not present on this Windows build: nothing to change or restore.
            missing += 1;
            continue;
        };
        saved.add(vec![DebloatBackup {
            id: format!("{}-{now_ms}-{index}", item.id),
            item_id: item.id.clone(),
            applied_at_ms: now_ms,
            key: format!("{TASK_PREFIX}{path}"),
            value_name: String::new(),
            original: Some(if enabled { "enabled" } else { "disabled" }.to_owned()),
        }])?;
        if let Err(error) = tasks::set_enabled(path, false) {
            saved.forget(1);
            return Err(DebloatError::Registry(error));
        }
        disabled += 1;
    }
    if disabled == 0 && missing > 0 {
        return Err(DebloatError::Registry(
            "none of these tasks exist on this PC".to_owned(),
        ));
    }
    Ok(format!("{disabled} scheduled task(s) disabled"))
}

mod tasks {
    //! Scheduled tasks through schtasks.exe. Task paths are passed as their
    //! own argv entries, never through a shell string.

    #[cfg(windows)]
    fn schtasks(args: &[&str]) -> Result<std::process::Output, String> {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new(core_system::os::windows_tool("schtasks"))
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|error| error.to_string())
    }

    /// `Some(enabled)` for an existing task, `None` when it doesn't exist.
    /// Reads the XML definition, whose element names are not localized.
    #[cfg(windows)]
    pub fn is_enabled(path: &str) -> Result<Option<bool>, String> {
        let output = schtasks(&["/Query", "/TN", path, "/XML"])?;
        if !output.status.success() {
            return Ok(None);
        }
        // schtasks emits UTF-16 or the OEM code page depending on the console;
        // strip NULs so both read as ASCII for the tag search.
        let text: String = String::from_utf8_lossy(&output.stdout)
            .chars()
            .filter(|c| *c != '\0')
            .collect();
        Ok(Some(!enabled_false(&text)))
    }

    #[cfg(windows)]
    pub fn set_enabled(path: &str, enabled: bool) -> Result<(), String> {
        let flag = if enabled { "/ENABLE" } else { "/DISABLE" };
        let output = schtasks(&["/Change", "/TN", path, flag])?;
        if output.status.success() {
            Ok(())
        } else {
            let message = core_system::os::console_text(&output.stderr)
                .trim()
                .to_owned();
            Err(if message.is_empty() {
                format!("could not change task {path} (administrator rights needed)")
            } else {
                message
            })
        }
    }

    /// The task's top-level settings say `<Enabled>false</Enabled>`.
    pub fn enabled_false(xml: &str) -> bool {
        let Some(settings) = xml.find("<Settings>") else {
            return false;
        };
        let end = xml[settings..]
            .find("</Settings>")
            .map_or(xml.len(), |offset| settings + offset);
        let block = &xml[settings..end];
        // Triggers have their own <Enabled>; only the one directly in
        // <Settings> (outside nested blocks such as <IdleSettings>) counts.
        let mut depth = 0i32;
        let mut index = 0;
        while index < block.len() {
            let rest = &block[index..];
            if rest.starts_with("<Enabled>") && depth == 1 {
                return rest["<Enabled>".len()..].trim_start().starts_with("false");
            }
            if rest.starts_with("</") {
                depth -= 1;
            } else if rest.starts_with('<') && !rest.starts_with("<!") && !rest.starts_with("<?") {
                let close = rest.find('>').unwrap_or(rest.len());
                if !rest[..close].ends_with('/') {
                    depth += 1;
                }
            }
            index += rest.chars().next().map_or(1, char::len_utf8);
        }
        false
    }

    #[cfg(not(windows))]
    pub fn is_enabled(_path: &str) -> Result<Option<bool>, String> {
        Ok(None)
    }

    #[cfg(not(windows))]
    pub fn set_enabled(_path: &str, _enabled: bool) -> Result<(), String> {
        Err("scheduled tasks are only supported on Windows".to_owned())
    }
}

/// Removes an Appx package for the current user. Not automatically
/// reversible: the app has to be reinstalled from the Store.
fn remove_app(package: &str) -> Result<(), DebloatError> {
    #[cfg(windows)]
    {
        if package.contains('\'') || package.contains('"') {
            return Err(DebloatError::Appx("invalid package name".to_owned()));
        }
        // A few apps have changed their name: "Old,New", as in `app_installed`.
        let names: Vec<String> = package
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(|name| format!("'{name}*'"))
            .collect();
        let names = names.join(",");
        let script = format!(
            "$p = {names} | ForEach-Object {{ Get-AppxPackage -Name $_ -ErrorAction SilentlyContinue }}; \
             if (-not $p) {{ Write-Error 'package is not installed for this user'; exit 3 }}; \
             $p | Remove-AppxPackage -ErrorAction Stop"
        );
        use std::os::windows::process::CommandExt;
        let output = std::process::Command::new(core_system::os::windows_tool("powershell"))
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW: no console flash
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .output()
            .map_err(|error| DebloatError::Appx(error.to_string()))?;
        if output.status.success() {
            Ok(())
        } else {
            let stderr = core_system::os::console_text(&output.stderr)
                .trim()
                .to_owned();
            Err(DebloatError::Appx(if stderr.is_empty() {
                format!("package {package} could not be removed")
            } else {
                stderr
            }))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = package;
        Err(DebloatError::Appx(
            "app removal is only supported on Windows".to_owned(),
        ))
    }
}

// -- Registry backend ------------------------------------------------------

#[cfg(windows)]
mod registry {
    use winreg::RegKey;
    use winreg::RegValue;
    use winreg::enums::{
        HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, HKEY_USERS, KEY_READ, KEY_WRITE,
        RegType,
    };

    #[derive(Clone, Copy)]
    enum Hive {
        CurrentUser,
        LocalMachine,
        ClassesRoot,
        Users,
    }

    impl Hive {
        fn handle(self) -> winreg::HKEY {
            match self {
                Hive::CurrentUser => HKEY_CURRENT_USER,
                Hive::LocalMachine => HKEY_LOCAL_MACHINE,
                Hive::ClassesRoot => HKEY_CLASSES_ROOT,
                Hive::Users => HKEY_USERS,
            }
        }
    }

    fn split_key(key: &str) -> Result<(Hive, &str), String> {
        let (hive, rest) = key.split_once('\\').unwrap_or((key, ""));
        let hive = match hive.trim().to_ascii_uppercase().as_str() {
            "HKEY_CURRENT_USER" | "HKCU" => Hive::CurrentUser,
            "HKEY_LOCAL_MACHINE" | "HKLM" => Hive::LocalMachine,
            "HKEY_CLASSES_ROOT" | "HKCR" => Hive::ClassesRoot,
            "HKEY_USERS" | "HKU" => Hive::Users,
            other => return Err(format!("unsupported registry hive: {other}")),
        };
        Ok((hive, rest))
    }

    fn value_name(name: &str) -> &str {
        if name == "@" { "" } else { name }
    }

    fn reg_type_to(vtype: RegType) -> u32 {
        vtype as u32
    }

    fn reg_type_from(raw: u32) -> RegType {
        match raw {
            1 => RegType::REG_SZ,
            2 => RegType::REG_EXPAND_SZ,
            3 => RegType::REG_BINARY,
            4 => RegType::REG_DWORD,
            7 => RegType::REG_MULTI_SZ,
            11 => RegType::REG_QWORD,
            _ => RegType::REG_NONE,
        }
    }

    fn to_hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn from_hex(text: &str) -> Result<Vec<u8>, String> {
        if !text.len().is_multiple_of(2) {
            return Err("odd hex payload".to_owned());
        }
        (0..text.len())
            .step_by(2)
            .map(|index| {
                u8::from_str_radix(&text[index..index + 2], 16).map_err(|error| error.to_string())
            })
            .collect()
    }

    /// Serializes a raw registry value as `raw:<type>:<hex>` so restore is
    /// byte-for-byte exact.
    fn serialize_raw(raw: &RegValue) -> String {
        format!(
            "raw:{}:{}",
            reg_type_to(raw.vtype.clone()),
            to_hex(&raw.bytes)
        )
    }

    pub fn read_raw(path: &str, name: &str) -> Result<Option<String>, String> {
        let (hive, subkey) = split_key(path)?;
        let root = RegKey::predef(hive.handle());
        let Ok(key) = root.open_subkey_with_flags(subkey, KEY_READ) else {
            return Ok(None);
        };
        match key.get_raw_value(value_name(name)) {
            Ok(raw) => Ok(Some(serialize_raw(&raw))),
            Err(_) => Ok(None),
        }
    }

    pub fn write(path: &str, name: &str, value: &str) -> Result<(), String> {
        let (hive, subkey) = split_key(path)?;
        let root = RegKey::predef(hive.handle());
        let name = value_name(name);
        if value == "delete" {
            // Neither a missing value nor a missing key needs anything done.
            let result = root
                .open_subkey_with_flags(subkey, KEY_WRITE)
                .and_then(|key| key.delete_value(name));
            return match result {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    Err(error.to_string())
                }
                _ => Ok(()),
            };
        }
        let (key, _) = root
            .create_subkey_with_flags(subkey, KEY_READ | KEY_WRITE)
            .map_err(|error| error.to_string())?;
        if value == super::EMPTY_KEY {
            return Ok(());
        }
        if let Some(hex) = value.strip_prefix("binary:") {
            let bytes = from_hex(hex)?;
            return key
                .set_raw_value(
                    name,
                    &RegValue {
                        bytes: bytes.into(),
                        vtype: RegType::REG_BINARY,
                    },
                )
                .map_err(|error| error.to_string());
        }
        if let Some(number) = value.strip_prefix("dword:") {
            let number: u32 = number
                .parse()
                .map_err(|error: std::num::ParseIntError| error.to_string())?;
            return key
                .set_value(name, &number)
                .map_err(|error| error.to_string());
        }
        if let Some(text) = value.strip_prefix("string:") {
            return key
                .set_value(name, &text)
                .map_err(|error| error.to_string());
        }
        key.set_value(name, &value)
            .map_err(|error| error.to_string())
    }

    /// Restores a backed-up original: raw values exactly, legacy textual
    /// values through the normal writer, `None` deletes the value.
    pub fn write_backup(path: &str, name: &str, original: Option<&str>) -> Result<(), String> {
        let Some(original) = original else {
            return write(path, name, "delete");
        };
        if let Some(rest) = original.strip_prefix("raw:") {
            let (raw_type, hex) = rest.split_once(':').unwrap_or(("1", rest));
            let raw_type: u32 = raw_type
                .parse()
                .map_err(|error: std::num::ParseIntError| error.to_string())?;
            let bytes = from_hex(hex)?;
            let (hive, subkey) = split_key(path)?;
            let root = RegKey::predef(hive.handle());
            let (key, _) = root
                .create_subkey_with_flags(subkey, KEY_READ | KEY_WRITE)
                .map_err(|error| error.to_string())?;
            return key
                .set_raw_value(
                    value_name(name),
                    &RegValue {
                        bytes: bytes.into(),
                        vtype: reg_type_from(raw_type),
                    },
                )
                .map_err(|error| error.to_string());
        }
        write(path, name, original)
    }

    /// Every value below a key, recursively: `(subkey path, value name, raw)`.
    pub fn snapshot_key(path: &str) -> Result<Vec<(String, String, Option<String>)>, String> {
        let (hive, subkey) = split_key(path)?;
        let root = RegKey::predef(hive.handle());
        let Ok(key) = root.open_subkey_with_flags(subkey, KEY_READ) else {
            return Ok(Vec::new());
        };
        let mut values = Vec::new();
        collect(&key, path, &mut values)?;
        Ok(values)
    }

    fn collect(
        key: &RegKey,
        path: &str,
        values: &mut Vec<(String, String, Option<String>)>,
    ) -> Result<(), String> {
        let before = values.len();
        for item in key.enum_values() {
            let (name, raw) = item.map_err(|error| error.to_string())?;
            values.push((path.to_owned(), name, Some(serialize_raw(&raw))));
        }
        if values.len() == before {
            // Being there is all that such a key says.
            let empty = Some(super::EMPTY_KEY.to_owned());
            values.push((path.to_owned(), String::new(), empty));
        }
        for item in key.enum_keys() {
            let name = item.map_err(|error| error.to_string())?;
            let child = key
                .open_subkey_with_flags(&name, KEY_READ)
                .map_err(|error| error.to_string())?;
            collect(&child, &format!("{path}\\{name}"), values)?;
        }
        Ok(())
    }

    pub fn delete_key(path: &str) -> Result<(), String> {
        let (hive, subkey) = split_key(path)?;
        let root = RegKey::predef(hive.handle());
        match root.delete_subkey_all(subkey) {
            // Two paths can lead to one key, which is gone after the first.
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        }
    }
}

#[cfg(not(windows))]
mod registry {
    // Non-Windows builds keep the logic testable without touching a registry.
    use std::sync::Mutex;

    static STORE: Mutex<Option<std::collections::HashMap<(String, String), String>>> =
        Mutex::new(None);

    fn with_store<T>(
        f: impl FnOnce(&mut std::collections::HashMap<(String, String), String>) -> T,
    ) -> T {
        let mut guard = STORE.lock().unwrap();
        f(guard.get_or_insert_with(std::collections::HashMap::new))
    }

    pub fn read_raw(path: &str, name: &str) -> Result<Option<String>, String> {
        Ok(with_store(|map| {
            map.get(&(path.into(), name.into())).cloned()
        }))
    }

    pub fn write(path: &str, name: &str, value: &str) -> Result<(), String> {
        with_store(|map| {
            let key = (path.into(), name.into());
            if value == "delete" {
                map.remove(&key);
            } else {
                map.insert(key, value.into());
            }
        });
        Ok(())
    }

    pub fn write_backup(path: &str, name: &str, original: Option<&str>) -> Result<(), String> {
        match original {
            Some(original) => write(path, name, original),
            None => write(path, name, "delete"),
        }
    }

    pub fn snapshot_key(_path: &str) -> Result<Vec<(String, String, Option<String>)>, String> {
        Ok(Vec::new())
    }

    pub fn delete_key(_path: &str) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_backup_cannot_reach_what_its_tweak_does_not() {
        let backup = |item: &str, key: &str, name: &str| DebloatBackup {
            id: "1".into(),
            item_id: item.into(),
            applied_at_ms: 1,
            key: key.into(),
            value_name: name.into(),
            original: Some("string:test".into()),
        };
        // Whatever a tweak changes can be taken back.
        for feature in all_features() {
            for change in &feature.apply {
                let own = backup(&feature.id, &change.key, &change.name);
                assert!(belongs_to_its_tweak(&own), "{}", change.key);
                if change.value == "deleteKey" {
                    let below = format!(r"{}\below", change.key);
                    assert!(belongs_to_its_tweak(&backup(&feature.id, &below, "any")));
                }
            }
        }
        // Also what it changed in an older version, but no other tweak may.
        for (item, key, name) in FORMERLY {
            assert!(all_features().any(|feature| feature.id == *item));
            assert!(belongs_to_its_tweak(&backup(item, key, name)), "{key}");
            assert!(!belongs_to_its_tweak(&backup("other", key, name)));
            assert!(!belongs_to_its_tweak(&backup(item, key, "Another")));
        }
        for task in &extras_file().tasks {
            for path in &task.tasks {
                let key = format!("{TASK_PREFIX}{path}");
                assert!(belongs_to_its_tweak(&backup(&task.id, &key, "")));
                assert!(!belongs_to_its_tweak(&backup("other", &key, "")));
            }
            let other = format!(r"{TASK_PREFIX}\Other");
            assert!(!belongs_to_its_tweak(&backup(&task.id, &other, "")));
        }
        let admin = all_features()
            .find(|feature| {
                let change = &feature.apply[0];
                whole_key(&change.key).starts_with("HKEY_LOCAL_MACHINE")
                    && change.value != "deleteKey"
            })
            .unwrap();
        let key = &admin.apply[0].key;
        for (key, name) in [
            (r"HKEY_LOCAL_MACHINE\SOFTWARE\UtilityTest", "Any"),
            (r"HKLM\SOFTWARE\UtilityTest", "Any"),
            (key.as_str(), "AnotherName"),
            (r"HKEY_USERS\.DEFAULT\Software", "Any"),
            (r"SOFTWARE\UtilityTest", "Any"),
        ] {
            assert!(
                !belongs_to_its_tweak(&backup(&admin.id, key, name)),
                "{key}"
            );
        }
        // And nothing at all is changed then.
        let dir = std::env::temp_dir().join(format!("debloat-foreign-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = DebloatBackups::open(&dir);
        let foreign = backup(&admin.id, r"HKEY_LOCAL_MACHINE\SOFTWARE\UtilityTest", "Any");
        store.save(std::slice::from_ref(&foreign)).unwrap();
        assert!(store.revert(&admin.id).is_err());
        assert_eq!(store.load().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn catalog_has_unique_ids_and_is_well_formed() {
        let all = catalog();
        assert!(all.len() > 200, "the full Win11Debloat catalog is imported");
        let mut ids = std::collections::HashSet::new();
        for item in &all {
            assert!(ids.insert(item.id.clone()), "duplicate id {}", item.id);
            assert!(!item.name.is_empty());
            assert!(!item.category.is_empty());
        }
        // Both kinds and both privileges are represented.
        assert!(all.iter().any(|item| item.kind == ChangeKind::Appx));
        assert!(all.iter().any(|item| item.kind == ChangeKind::Registry));
        assert!(all.iter().any(|item| item.privilege == Privilege::Elevated));
        assert!(all.iter().any(|item| item.privilege == Privilege::Standard));
    }

    #[test]
    fn every_item_has_a_readable_name() {
        // Raw identifiers have no spaces ("DisableTelemetry"). Apps are
        // checked against the labels instead, since a few keep their package
        // name as their real name (Flipboard).
        for item in catalog() {
            assert_ne!(
                item.description, item.name,
                "{} has no description",
                item.id
            );
            if item.kind == ChangeKind::Appx {
                assert!(
                    labels().apps.contains_key(&item.target),
                    "{} is not labeled",
                    item.id
                );
            } else {
                assert!(item.name.contains(' '), "{} is not labeled", item.id);
            }
        }
        // Every label belongs to an item, so renames upstream are noticed.
        let file = catalog_file();
        for id in labels().features.keys() {
            assert!(
                file.features.iter().any(|feature| &feature.id == id)
                    || core_model::STORE && NOT_IN_THE_STORE.contains(&id.as_str()),
                "stale label {id}"
            );
        }
        for package in labels().apps.keys() {
            assert!(
                file.apps.iter().any(|app| &app.package == package),
                "stale label {package}"
            );
        }
    }

    #[test]
    fn choice_groups_have_alternatives() {
        let mut groups = std::collections::HashMap::<String, usize>::new();
        for item in catalog() {
            if let Some(choice) = item.choice {
                *groups.entry(choice).or_default() += 1;
            }
        }
        assert!(groups.contains_key("alttab"));
        assert!(groups.values().all(|count| *count >= 2), "{groups:?}");
    }

    #[test]
    fn registry_targets_compare_with_raw_values() {
        // dword:1 is REG_DWORD 01 00 00 00.
        assert!(value_matches("dword:1", Some("raw:4:01000000")));
        assert!(!value_matches("dword:1", Some("raw:4:00000000")));
        assert!(!value_matches("dword:1", None));
        assert!(value_matches("delete", None));
        assert!(!value_matches("delete", Some("raw:4:00000000")));
        // "Deny" as REG_SZ: UTF-16LE plus the terminating null.
        assert!(value_matches(
            "string:Deny",
            Some("raw:1:440065006e0079000000")
        ));
        assert!(value_matches("binary:0aFF", Some("raw:3:0aff")));
        assert!(!value_matches("binary:0aff", Some("raw:4:0aff0000")));
    }

    #[test]
    fn apps_match_like_removal_does() {
        let installed = vec![
            "microsoft.bingnews".to_owned(),
            "spotifyab.spotifymusic".to_owned(),
        ];
        assert!(app_installed("Microsoft.BingNews", &installed));
        assert!(app_installed(
            "Microsoft.PCManager,SpotifyAB.SpotifyMusic",
            &installed
        ));
        assert!(!app_installed("Microsoft.BingSports", &installed));
    }

    #[test]
    fn empty_selection_yields_empty_plan() {
        let plan = build_plan(&[], 1).unwrap();
        assert!(plan.items.is_empty() && plan.changes.is_empty());
    }

    #[test]
    fn multi_value_items_plan_every_change() {
        let all = catalog();
        let multi = all
            .iter()
            .filter(|item| item.kind == ChangeKind::Registry)
            .max_by_key(|item| {
                build_plan(std::slice::from_ref(&item.id), 1)
                    .map(|plan| plan.changes.len())
                    .unwrap_or(0)
            })
            .unwrap();
        let plan = build_plan(std::slice::from_ref(&multi.id), 1).unwrap();
        assert!(
            plan.changes.len() > 1,
            "the largest feature has several registry values"
        );
        assert!(plan.changes.iter().all(|change| change.item_id == multi.id));
    }

    #[test]
    fn apply_backs_up_and_revert_restores() {
        let dir = std::env::temp_dir().join(format!("debloat-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let backups = DebloatBackups::open(&dir);

        // A scratch key so the test never touches real user settings.
        let key = r"HKEY_CURRENT_USER\Software\WindowsAllInOneUtility\tests";
        registry::write(key, "Seeded", "string:original").unwrap();
        let seeded = registry::read_raw(key, "Seeded").unwrap();
        let item = DebloatItem {
            id: "test-item".to_owned(),
            category: "Test".to_owned(),
            name: "Test item".to_owned(),
            description: String::new(),
            recommendation: Recommendation::Safe,
            privilege: Privilege::Standard,
            kind: ChangeKind::Registry,
            target: key.to_owned(),
            windows11_only: false,
            choice: None,
        };
        let plan = DebloatPlan {
            plan_id: "test-plan".to_owned(),
            items: vec![item],
            changes: vec![
                RegistryChange {
                    item_id: "test-item".to_owned(),
                    key: key.to_owned(),
                    value_name: "Seeded".to_owned(),
                    value: "string:changed".to_owned(),
                },
                RegistryChange {
                    item_id: "test-item".to_owned(),
                    key: key.to_owned(),
                    value_name: "Fresh".to_owned(),
                    value: "dword:7".to_owned(),
                },
            ],
            created_at_ms: 1,
        };

        let report = apply(&plan, &backups, 1).unwrap();
        assert_eq!(report.failed_count, 0, "{:?}", report.receipts);
        assert_eq!(report.applied_count, 1);
        assert!(registry::read_raw(key, "Fresh").unwrap().is_some());

        assert!(backups.revert("test-item").unwrap());
        assert_eq!(registry::read_raw(key, "Seeded").unwrap(), seeded);
        assert_eq!(registry::read_raw(key, "Fresh").unwrap(), None);
        assert!(
            !backups.revert("test-item").unwrap(),
            "nothing left to restore"
        );

        registry::delete_key(key).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_damaged_list_of_backups_is_never_written_over() {
        let dir = std::env::temp_dir().join(format!("debloat-damaged-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let backups = DebloatBackups::open(&dir);
        std::fs::write(backups.path(), "[{").unwrap();
        let plan = build_plan(&[], 1).unwrap();
        assert!(apply(&plan, &backups, 1).is_err());
        assert!(backups.revert("anything").is_err());
        assert_eq!(std::fs::read(backups.path()).unwrap(), b"[{");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_deleted_key_comes_back_with_everything_in_it() {
        let dir = std::env::temp_dir().join(format!("debloat-key-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let backups = DebloatBackups::open(&dir);
        let key = r"HKEY_CURRENT_USER\Software\WindowsAllInOneUtility\tests-key";
        registry::write(key, "@", "string:default").unwrap();
        registry::write(&format!(r"{key}\Sub"), "Number", "dword:3").unwrap();
        registry::write(&format!(r"{key}\Empty"), "", EMPTY_KEY).unwrap();
        let before = registry::snapshot_key(key).unwrap();
        assert_eq!(before.len(), 3);
        let mut item = catalog().remove(0);
        item.id = "test-key".to_owned();
        item.kind = ChangeKind::Registry;
        let change = RegistryChange {
            item_id: item.id.clone(),
            key: key.to_owned(),
            value_name: String::new(),
            value: "deleteKey".to_owned(),
        };
        let plan = DebloatPlan {
            plan_id: "test-key".to_owned(),
            items: vec![item],
            // The same key by two ways, as with HKCR and HKLM\Software\Classes.
            changes: vec![change.clone(), change],
            created_at_ms: 1,
        };
        let report = apply(&plan, &backups, 1).unwrap();
        assert_eq!(report.failed_count, 0, "{:?}", report.receipts);
        assert!(registry::snapshot_key(key).unwrap().is_empty());
        assert!(backups.revert("test-key").unwrap());
        assert_eq!(registry::snapshot_key(key).unwrap(), before);
        registry::delete_key(key).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn backups_without_a_hive_find_theirs() {
        let (item, change) = all_features()
            .find_map(|feature| {
                let change = feature.apply.iter().find(|c| c.value == "deleteKey")?;
                Some((feature.id.clone(), change.key.clone()))
            })
            .expect("some tweaks delete a key");
        let (_, rest) = change.split_once('\\').unwrap();
        assert_eq!(with_hive(&item, rest), change);
        assert_eq!(with_hive(&item, &change), change);
    }

    #[test]
    fn presets_reference_only_reversible_items() {
        let catalog = catalog();
        for preset in presets() {
            assert!(!preset.item_ids.is_empty());
            for id in &preset.item_ids {
                let item = catalog
                    .iter()
                    .find(|item| &item.id == id)
                    .unwrap_or_else(|| panic!("{id} missing"));
                assert_ne!(
                    item.kind,
                    ChangeKind::Appx,
                    "{id}: presets must not remove apps"
                );
                assert_ne!(
                    item.recommendation,
                    Recommendation::Danger,
                    "{id}: no dangerous items in presets"
                );
            }
        }
    }

    #[test]
    fn the_store_edition_leaves_the_protection_of_windows_alone() {
        let all: CatalogFile = serde_json::from_str(CATALOG_JSON).unwrap();
        for id in NOT_IN_THE_STORE {
            assert!(
                all.features.iter().any(|f| f.id == id),
                "{id} is no longer there"
            );
        }
        let count = all.features.len();
        let store = for_the_store(all);
        assert_eq!(store.features.len(), count - NOT_IN_THE_STORE.len());
        for feature in &store.features {
            assert!(!feature.apply.is_empty(), "{} does nothing", feature.id);
            for change in &feature.apply {
                let key = change.key.to_lowercase();
                assert!(
                    !key.contains("defender") && !key.contains("bitlocker"),
                    "{key}"
                );
            }
        }
        let mut kept = presets();
        presets_for_the_store(&mut kept);
        for preset in kept {
            assert!(!preset.item_ids.is_empty());
            assert!(
                !preset
                    .item_ids
                    .iter()
                    .any(|id| NOT_IN_THE_STORE.contains(&id.as_str())),
                "{}",
                preset.id
            );
        }
    }

    #[test]
    fn windows_10_gets_its_own_switch_and_nothing_of_11() {
        let all = catalog();
        for id in ONLY_ON_11 {
            assert!(
                all.iter().any(|item| item.id == id),
                "{id} is no longer there"
            );
        }
        let mut kept: Vec<DebloatPreset> = serde_json::from_str(PRESETS_JSON).unwrap();
        without(&mut kept, &ONLY_ON_11);
        assert!(kept.iter().all(|preset| !preset.item_ids.is_empty()));
        let news = news_of_windows_10(serde_json::from_str(EXTRAS_JSON).unwrap());
        let item = news
            .features
            .iter()
            .find(|f| f.id == "x-disablewidgets")
            .unwrap();
        assert_eq!(
            (item.apply.len(), item.apply[0].name.as_str()),
            (1, "EnableFeeds")
        );
        // Applied before, it can still be undone.
        assert!(
            catalog_here(&["w11-disablerecall".to_owned()])
                .iter()
                .any(|item| item.id == "w11-disablerecall")
        );
    }

    #[test]
    fn presets_nest() {
        let all = presets();
        let ids = |name: &str| all.iter().find(|p| p.id == name).unwrap().item_ids.clone();
        let (light, balanced, aggressive) = (ids("light"), ids("balanced"), ids("aggressive"));
        assert!(light.iter().all(|id| balanced.contains(id)));
        assert!(balanced.iter().all(|id| aggressive.contains(id)));
    }

    #[test]
    fn extras_are_planned_like_catalog_items() {
        let plan = build_plan(&["svc-diagtrack".into(), "task-ceip".into()], 1).unwrap();
        assert_eq!(plan.items.len(), 2);
        assert_eq!(plan.changes.len(), 1);
        assert!(plan.changes[0].key.ends_with(r"Services\DiagTrack"));
        assert_eq!(plan.items[1].kind, ChangeKind::ScheduledTask);
    }

    #[test]
    fn task_xml_enabled_flag_ignores_nested_blocks() {
        let enabled = "<Task><Settings><IdleSettings><Enabled>false</Enabled></IdleSettings><Enabled>true</Enabled></Settings></Task>";
        let disabled = "<Task><Triggers><BootTrigger><Enabled>true</Enabled></BootTrigger></Triggers><Settings><Enabled>false</Enabled></Settings></Task>";
        let implicit = "<Task><Settings><Priority>7</Priority></Settings></Task>";
        assert!(!tasks::enabled_false(enabled));
        assert!(tasks::enabled_false(disabled));
        assert!(!tasks::enabled_false(implicit));
    }

    /// An item of its own for a test, and the plan for it alone.
    fn plan_for(id: &str, changes: &[(&str, &str, &str)]) -> DebloatPlan {
        let mut item = catalog().remove(0);
        item.id = id.to_owned();
        item.kind = ChangeKind::Registry;
        DebloatPlan {
            plan_id: id.to_owned(),
            items: vec![item],
            changes: changes
                .iter()
                .map(|(key, name, value)| RegistryChange {
                    item_id: id.to_owned(),
                    key: (*key).to_owned(),
                    value_name: (*name).to_owned(),
                    value: (*value).to_owned(),
                })
                .collect(),
            created_at_ms: 1,
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("debloat-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(windows)]
    #[test]
    fn a_tweak_that_fails_halfway_leaves_nothing_changed() {
        let dir = scratch("half");
        let backups = DebloatBackups::open(&dir);
        let key = r"HKEY_CURRENT_USER\Software\WindowsAllInOneUtility\tests-half";
        registry::write(key, "Seeded", "string:original").unwrap();
        let before = registry::snapshot_key(key).unwrap();
        let plan = plan_for(
            "test-half",
            &[
                (key, "Seeded", "string:changed"),
                (key, "Fresh", "dword:7"),
                // As without administrator rights.
                (r"HKEY_NOWHERE\Software", "Any", "dword:1"),
            ],
        );
        let report = apply(&plan, &backups, 1).unwrap();
        assert_eq!((report.applied_count, report.failed_count), (0, 1));
        assert_eq!(registry::snapshot_key(key).unwrap(), before);
        assert!(backups.load().is_empty(), "there is nothing to take back");
        registry::delete_key(key).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_failure_does_not_take_back_what_was_done_before() {
        let dir = scratch("earlier");
        let backups = DebloatBackups::open(&dir);
        let key = r"HKEY_CURRENT_USER\Software\WindowsAllInOneUtility\tests-earlier";
        let first = plan_for("test-earlier", &[(key, "Kept", "dword:1")]);
        assert_eq!(apply(&first, &backups, 1).unwrap().failed_count, 0);
        let second = plan_for(
            "test-earlier",
            &[
                (key, "Kept", "dword:2"),
                (r"HKEY_NOWHERE\x", "Any", "dword:1"),
            ],
        );
        assert_eq!(apply(&second, &backups, 2).unwrap().failed_count, 1);
        assert!(value_matches(
            "dword:1",
            registry::read_raw(key, "Kept").unwrap().as_deref()
        ));
        assert_eq!(backups.load().len(), 1, "the first run can be reverted");
        assert!(backups.revert("test-earlier").unwrap());
        assert_eq!(registry::read_raw(key, "Kept").unwrap(), None);
        registry::delete_key(key).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }
}
