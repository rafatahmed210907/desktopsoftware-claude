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

fn catalog_file() -> &'static CatalogFile {
    static CATALOG: OnceLock<CatalogFile> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(CATALOG_JSON).expect("the embedded debloat catalog is valid JSON")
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
    DebloatItem {
        id: feature.id.clone(),
        category: feature.category.clone(),
        name: feature.name.clone(),
        description: feature.description.clone(),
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
    }
}

fn item_for_app(app: &CatalogApp) -> DebloatItem {
    DebloatItem {
        id: app.id.clone(),
        category: app.category.clone(),
        name: app.name.clone(),
        description: app.description.clone(),
        recommendation: app.recommendation,
        privilege: Privilege::Standard,
        kind: ChangeKind::Appx,
        target: app.package.clone(),
        windows11_only: false,
    }
}

/// The whole catalog: registry features plus bundled apps.
pub fn catalog() -> Vec<DebloatItem> {
    let file = catalog_file();
    let mut items: Vec<DebloatItem> = file.features.iter().map(item_for_feature).collect();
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
        if let Some(feature) = file.features.iter().find(|feature| &feature.id == id) {
            items.push(item_for_feature(feature));
            for change in &feature.apply {
                changes.push(RegistryChange {
                    item_id: feature.id.clone(),
                    key: change.key.clone(),
                    value_name: change.name.clone(),
                    value: change.value.clone(),
                });
            }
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

    pub fn load(&self) -> Vec<DebloatBackup> {
        std::fs::read_to_string(self.path())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn save(&self, backups: &[DebloatBackup]) -> Result<(), DebloatError> {
        let temp = self.dir.join("debloat-backups.json.tmp");
        std::fs::write(
            &temp,
            serde_json::to_vec_pretty(backups).unwrap_or_default(),
        )?;
        std::fs::rename(&temp, self.path())?;
        Ok(())
    }

    /// Revert one item: every backed-up value is restored in reverse order.
    /// Returns true when something was restored.
    pub fn revert(&self, item_id: &str) -> Result<bool, DebloatError> {
        let mut backups = self.load();
        let mut restored = 0;
        while let Some(index) = backups.iter().rposition(|backup| backup.item_id == item_id) {
            let backup = backups.remove(index);
            registry::write_backup(&backup.key, &backup.value_name, backup.original.as_deref())
                .map_err(DebloatError::Registry)?;
            restored += 1;
        }
        if restored == 0 {
            return Ok(false);
        }
        self.save(&backups)?;
        Ok(true)
    }
}

// -- Apply -----------------------------------------------------------------

/// Apply a plan. Every registry value is backed up before it is overwritten.
pub fn apply(
    plan: &DebloatPlan,
    backups: &DebloatBackups,
    now_ms: i64,
) -> Result<DebloatReport, DebloatError> {
    let mut saved = backups.load();
    let mut receipts = Vec::new();
    for item in &plan.items {
        let result = if item.kind == ChangeKind::Appx {
            remove_app(&item.target).map(|()| "app package removed".to_owned())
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
                detail: error.to_string(),
            }),
        }
    }
    backups.save(&saved)?;
    let applied_count = receipts.iter().filter(|receipt| receipt.applied).count();
    let failed_count = receipts.len() - applied_count;
    Ok(DebloatReport {
        plan_id: plan.plan_id.clone(),
        receipts,
        applied_count,
        failed_count,
    })
}

fn apply_item(
    item: &DebloatItem,
    changes: &[&RegistryChange],
    saved: &mut Vec<DebloatBackup>,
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
            for (offset, (key, value_name, original)) in snapshot.into_iter().enumerate() {
                saved.push(DebloatBackup {
                    id: format!("{}-{now_ms}-{index}-{offset}", item.id),
                    item_id: item.id.clone(),
                    applied_at_ms: now_ms,
                    key,
                    value_name,
                    original,
                });
            }
            registry::delete_key(&change.key).map_err(DebloatError::Registry)?;
            applied += 1;
            continue;
        }
        let original =
            registry::read_raw(&change.key, &change.value_name).map_err(DebloatError::Registry)?;
        // Back up first; if this write fails the original is still safe.
        saved.push(DebloatBackup {
            id: format!("{}-{now_ms}-{index}", item.id),
            item_id: item.id.clone(),
            applied_at_ms: now_ms,
            key: change.key.clone(),
            value_name: change.value_name.clone(),
            original,
        });
        registry::write(&change.key, &change.value_name, &change.value)
            .map_err(DebloatError::Registry)?;
        applied += 1;
    }
    Ok(format!("{applied} registry value(s) updated"))
}

/// Removes an Appx package for the current user. Not automatically
/// reversible: the app has to be reinstalled from the Store.
fn remove_app(package: &str) -> Result<(), DebloatError> {
    #[cfg(windows)]
    {
        if package.contains('\'') || package.contains('"') {
            return Err(DebloatError::Appx("invalid package name".to_owned()));
        }
        let script = format!(
            "$p = Get-AppxPackage -Name '{package}*' -ErrorAction SilentlyContinue; \
             if (-not $p) {{ Write-Error 'package is not installed for this user'; exit 3 }}; \
             $p | Remove-AppxPackage -ErrorAction Stop"
        );
        let output = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ])
            .output()
            .map_err(|error| DebloatError::Appx(error.to_string()))?;
        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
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
        let (key, _) = root
            .create_subkey_with_flags(subkey, KEY_READ | KEY_WRITE)
            .map_err(|error| error.to_string())?;
        let name = value_name(name);

        if value == "delete" {
            let _ = key.delete_value(name);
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
        collect(&key, subkey, &mut values)?;
        Ok(values)
    }

    fn collect(
        key: &RegKey,
        path: &str,
        values: &mut Vec<(String, String, Option<String>)>,
    ) -> Result<(), String> {
        for item in key.enum_values() {
            let (name, raw) = item.map_err(|error| error.to_string())?;
            values.push((path.to_owned(), name, Some(serialize_raw(&raw))));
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
        root.delete_subkey_all(subkey)
            .map_err(|error| error.to_string())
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
}
