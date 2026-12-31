// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Shared data transfer objects between the Rust backend and the frontend.
//!
//! Every metric that a machine may not expose is represented as a
//! [`Metric`], so the UI can distinguish a real value from an unsupported
//! one instead of showing a misleading `0`.

use serde::{Deserialize, Serialize};

/// Which edition is being built. `UTILITY_EDITION=store` at build time makes
/// the one for the Microsoft Store; see `docs/microsoft-store.md`.
pub const STORE: bool = is_store(option_env!("UTILITY_EDITION"));
/// The name of the app in this edition.
pub const APP_NAME: &str = if STORE {
    "Desktop Utility & Widgets"
} else {
    "Windows All-in-One Utility"
};

/// The same where there is little room.
pub const SHORT_NAME: &str = if STORE {
    "Desktop Utility"
} else {
    "All-in-One Utility"
};

const fn is_store(edition: Option<&str>) -> bool {
    match edition {
        Some(name) => matches!(name.as_bytes(), b"store"),
        None => false,
    }
}

/// A value that may be unavailable on this machine, with the reason why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Metric<T> {
    /// The value was measured successfully.
    Available { value: T },
    /// The value cannot be obtained here (driver, admin rights, hardware...).
    Unavailable { reason: String },
}

/// Serde default for metrics added after a snapshot format was saved.
pub fn not_sampled<T>() -> Metric<T> {
    Metric::unavailable("not sampled")
}

impl<T> Metric<T> {
    pub fn available(value: T) -> Self {
        Self::Available { value }
    }

    /// Marks a metric as unavailable, explaining what would be required.
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::Unavailable {
            reason: reason.into(),
        }
    }

    pub fn value(&self) -> Option<&T> {
        match self {
            Self::Available { value } => Some(value),
            Self::Unavailable { .. } => None,
        }
    }

    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available { .. })
    }

    /// Maps the inner value, preserving an unavailable reason.
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Metric<U> {
        match self {
            Self::Available { value } => Metric::Available { value: f(value) },
            Self::Unavailable { reason } => Metric::Unavailable { reason },
        }
    }
}

/// Point-in-time view of the machine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSnapshot {
    /// Unix milliseconds when the sample was taken.
    pub captured_at_ms: i64,
    pub cpu: CpuSnapshot,
    pub gpu: GpuSnapshot,
    pub memory: MemorySnapshot,
    pub network: NetworkSnapshot,
    /// Machine-wide disk throughput.
    #[serde(default)]
    pub disk: DiskIoSnapshot,
    pub uptime_seconds: u64,
    /// Frames per second of the app in front.
    #[serde(default = "not_sampled")]
    pub frame_rate: Metric<f32>,
}

/// Read/write rates summed over all local disks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskIoSnapshot {
    pub read_bytes_per_sec: u64,
    pub write_bytes_per_sec: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuSnapshot {
    pub name: String,
    pub usage_percent: f32,
    pub cores: usize,
    pub temperature_c: Metric<f32>,
    pub package_watts: Metric<f32>,
    /// Usage of each logical core (0-100).
    #[serde(default)]
    pub per_core: Vec<f32>,
    /// Current clock in MHz.
    #[serde(default = "not_sampled")]
    pub clock_mhz: Metric<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuSnapshot {
    pub name: String,
    pub usage_percent: Metric<f32>,
    pub temperature_c: Metric<f32>,
    pub power_watts: Metric<f32>,
    pub memory_used_mb: Metric<u64>,
    pub memory_total_mb: Metric<u64>,
    /// Graphics (core) clock in MHz.
    #[serde(default = "not_sampled")]
    pub core_clock_mhz: Metric<u32>,
    /// Video memory clock in MHz.
    #[serde(default = "not_sampled")]
    pub memory_clock_mhz: Metric<u32>,
    /// Fan speed as a percentage of its maximum.
    #[serde(default = "not_sampled")]
    pub fan_percent: Metric<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemorySnapshot {
    pub used_mb: u64,
    pub total_mb: u64,
    pub usage_percent: f32,
    pub swap_used_mb: u64,
    pub swap_total_mb: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkSnapshot {
    pub interface_name: String,
    pub rx_bytes_per_sec: u64,
    pub tx_bytes_per_sec: u64,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
}

/// One compact history sample used by charts and persisted to SQLite.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricSample {
    pub t_ms: i64,
    pub cpu_percent: f32,
    pub ram_percent: f32,
    pub gpu_percent: Option<f32>,
    pub rx_bytes_per_sec: u64,
    pub tx_bytes_per_sec: u64,
}

impl MetricSample {
    /// Reduces a full snapshot to a compact sample.
    pub fn from_snapshot(snapshot: &SystemSnapshot) -> Self {
        Self {
            t_ms: snapshot.captured_at_ms,
            cpu_percent: snapshot.cpu.usage_percent,
            ram_percent: snapshot.memory.usage_percent,
            gpu_percent: snapshot.gpu.usage_percent.value().copied(),
            rx_bytes_per_sec: snapshot.network.rx_bytes_per_sec,
            tx_bytes_per_sec: snapshot.network.tx_bytes_per_sec,
        }
    }
}

/// Kind of storage device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiskKind {
    Ssd,
    Hdd,
    Removable,
    Unknown,
}

/// Health verdict for a disk. Missing data is `Unknown` with a reason,
/// never an optimistic `Good`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum DiskHealth {
    Good,
    Warning { reason: String },
    Critical { reason: String },
    Unknown { reason: String },
}

impl DiskHealth {
    /// Interprets a wear reading (percent of life remaining).
    pub fn from_wear(percent_remaining: u8) -> Self {
        match percent_remaining {
            0..=10 => Self::Critical {
                reason: format!("{percent_remaining}% life remaining"),
            },
            11..=25 => Self::Warning {
                reason: format!("{percent_remaining}% life remaining"),
            },
            _ => Self::Good,
        }
    }
}

/// A storage volume with capacity and health information.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskInfo {
    pub id: String,
    pub name: String,
    pub mount: String,
    pub kind: DiskKind,
    pub file_system: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
    pub health: DiskHealth,
    /// Optional SMART details; empty when the drive exposes none.
    #[serde(default)]
    pub smart: DiskSmart,
}

/// Best-effort SMART details for a volume's underlying physical drive.
/// Every field is optional: Windows exposes different counters per drive.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskSmart {
    /// Current drive temperature in degrees Celsius.
    pub temperature_c: Option<u8>,
    /// Percentage of the rated endurance already used (0-100).
    pub wear_percent: Option<u8>,
    /// Hours the drive has been powered on.
    pub power_on_hours: Option<u32>,
    /// Total read errors reported by the drive.
    pub read_errors: Option<u64>,
    /// Total write errors reported by the drive.
    pub write_errors: Option<u64>,
    /// Whether SMART predicts a failure.
    pub predict_failure: Option<bool>,
    /// Estimated life remaining (0-100). NVMe: 100 minus Percentage Used;
    /// SATA SSD: the vendor's remaining-life attribute. Never set for hard
    /// disks, which have no such measure.
    #[serde(default)]
    pub health_percent: Option<u8>,
    /// Sectors the drive has remapped (ATA attribute 5).
    #[serde(default)]
    pub reallocated_sectors: Option<u64>,
    /// Unstable sectors waiting to be remapped (ATA attribute 197).
    #[serde(default)]
    pub pending_sectors: Option<u64>,
    /// Uncorrectable sectors (ATA 198) or NVMe media and data integrity
    /// errors.
    #[serde(default)]
    pub uncorrectable_errors: Option<u64>,
    /// Total data the host has read and written (NVMe).
    #[serde(default)]
    pub data_read_bytes: Option<u64>,
    #[serde(default)]
    pub data_written_bytes: Option<u64>,
    /// Where the readings came from: "NVMe health log", "ATA SMART" or
    /// "Windows storage".
    #[serde(default)]
    pub source: Option<String>,
    /// Why the health percentage (or SMART as a whole) couldn't be read.
    #[serde(default)]
    pub unavailable_reason: Option<String>,
}

impl DiskSmart {
    /// True when the drive exposed no SMART counter at all.
    pub fn is_empty(&self) -> bool {
        self.temperature_c.is_none()
            && self.wear_percent.is_none()
            && self.power_on_hours.is_none()
            && self.read_errors.is_none()
            && self.write_errors.is_none()
            && self.predict_failure.is_none()
            && self.health_percent.is_none()
            && self.reallocated_sectors.is_none()
            && self.pending_sectors.is_none()
            && self.uncorrectable_errors.is_none()
    }
}

/// A cleaner category the user can select.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CleanTarget {
    UserTemp,
    WindowsTemp,
    Prefetch,
    RecycleBin,
    ThumbnailCache,
    ChromeCache,
    EdgeCache,
    BraveCache,
    OperaCache,
    FirefoxCache,
    ShaderCache,
    CrashDumps,
    WindowsUpdateCache,
    DeliveryOptimization,
    WindowsLogs,
    AppCaches,
    DevCaches,
}

impl CleanTarget {
    /// Every category, in display order.
    pub const ALL: [CleanTarget; 17] = [
        Self::UserTemp,
        Self::WindowsTemp,
        Self::Prefetch,
        Self::RecycleBin,
        Self::ThumbnailCache,
        Self::ChromeCache,
        Self::EdgeCache,
        Self::BraveCache,
        Self::OperaCache,
        Self::FirefoxCache,
        Self::ShaderCache,
        Self::CrashDumps,
        Self::WindowsUpdateCache,
        Self::DeliveryOptimization,
        Self::WindowsLogs,
        Self::AppCaches,
        Self::DevCaches,
    ];

    /// Minimum privilege: `true` when the category needs elevation.
    pub fn requires_admin(self) -> bool {
        matches!(
            self,
            Self::WindowsTemp
                | Self::Prefetch
                | Self::WindowsUpdateCache
                | Self::DeliveryOptimization
                | Self::WindowsLogs
        )
    }

    /// Human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            Self::UserTemp => "User temporary files",
            Self::WindowsTemp => "Windows temporary files",
            Self::Prefetch => "Prefetch cache",
            Self::RecycleBin => "Recycle Bin",
            Self::ThumbnailCache => "Thumbnail and icon cache",
            Self::ChromeCache => "Google Chrome cache",
            Self::EdgeCache => "Microsoft Edge cache",
            Self::BraveCache => "Brave cache",
            Self::OperaCache => "Opera cache",
            Self::FirefoxCache => "Firefox cache",
            Self::ShaderCache => "GPU shader caches",
            Self::CrashDumps => "Crash dumps and error reports",
            Self::WindowsUpdateCache => "Windows Update downloads",
            Self::DeliveryOptimization => "Delivery Optimization cache",
            Self::WindowsLogs => "Windows setup and servicing logs",
            Self::AppCaches => "App caches (Discord, VS Code, Slack, Teams, Spotify)",
            Self::DevCaches => "Developer caches (npm, pip, NuGet, Yarn)",
        }
    }

    /// Stable kebab-case id (plan ids, logs).
    pub fn slug(self) -> &'static str {
        match self {
            Self::UserTemp => "user-temp",
            Self::WindowsTemp => "windows-temp",
            Self::Prefetch => "prefetch",
            Self::RecycleBin => "recycle-bin",
            Self::ThumbnailCache => "thumbnail-cache",
            Self::ChromeCache => "chrome-cache",
            Self::EdgeCache => "edge-cache",
            Self::BraveCache => "brave-cache",
            Self::OperaCache => "opera-cache",
            Self::FirefoxCache => "firefox-cache",
            Self::ShaderCache => "shader-cache",
            Self::CrashDumps => "crash-dumps",
            Self::WindowsUpdateCache => "windows-update-cache",
            Self::DeliveryOptimization => "delivery-optimization",
            Self::WindowsLogs => "windows-logs",
            Self::AppCaches => "app-caches",
            Self::DevCaches => "dev-caches",
        }
    }

    /// Executables that hold this category's files open; cleaning while
    /// they run mostly fails on locked files.
    pub fn owner_processes(self) -> &'static [&'static str] {
        match self {
            Self::ChromeCache => &["chrome.exe"],
            Self::EdgeCache => &["msedge.exe"],
            Self::BraveCache => &["brave.exe"],
            Self::OperaCache => &["opera.exe"],
            Self::FirefoxCache => &["firefox.exe"],
            Self::AppCaches => &[
                "discord.exe",
                "code.exe",
                "slack.exe",
                "teams.exe",
                "spotify.exe",
            ],
            _ => &[],
        }
    }
}

/// Why a path was excluded from a clean plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SkipReason {
    TooRecent,
    ReparsePoint,
    OutsideAllowlist,
    Locked,
    Directory,
}

/// One candidate file in a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedFile {
    pub path: String,
    pub size_bytes: u64,
    pub modified_ms: i64,
}

/// A file that was skipped, with the reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedFile {
    pub path: String,
    pub reason: SkipReason,
}

/// Dry-run result for one target: what would be cleaned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanPlan {
    /// Identifies this plan; must be presented when executing it.
    pub plan_id: String,
    pub target: CleanTarget,
    pub files: Vec<PlannedFile>,
    pub skipped: Vec<SkippedFile>,
    pub total_bytes: u64,
    pub created_at_ms: i64,
    /// Running apps that lock files in this category (close them first).
    #[serde(default)]
    pub running_apps: Vec<String>,
}

/// Outcome of executing one item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanReceipt {
    pub path: String,
    pub size_bytes: u64,
    pub status: CleanStatus,
    /// Quarantine entry id, so the file can be restored.
    pub restore_id: Option<String>,
}

/// Per-item result status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum CleanStatus {
    Quarantined,
    Emptied,
    Failed { error: String },
}

/// Aggregate result of executing a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanReport {
    pub plan_id: String,
    pub target: CleanTarget,
    pub freed_bytes: u64,
    pub receipts: Vec<CleanReceipt>,
    pub finished_at_ms: i64,
}

/// A quarantined file that can be restored or purged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuarantineEntry {
    pub id: String,
    pub original_path: String,
    pub size_bytes: u64,
    pub quarantined_at_ms: i64,
    pub expires_at_ms: i64,
    pub sha256: String,
}

/// Privilege tier an operation runs at. L2 (security policy changes) is
/// never implemented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Privilege {
    /// Runs as the signed-in user, no elevation.
    Standard,
    /// Needs the elevated helper.
    Elevated,
}

/// Result of an audited operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuditOutcome {
    Success,
    Failure,
    Cancelled,
    Denied,
}

/// One append-only audit record. Target paths are stored hashed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub id: String,
    pub at_ms: i64,
    pub operation: String,
    pub phase: String,
    pub actor: String,
    pub privilege: Privilege,
    pub outcome: AuditOutcome,
    /// HMAC of the target path, never the path itself.
    pub target_hash: String,
    pub risk: String,
    pub detail: String,
    pub session: String,
    pub version: String,
}

/// Where a startup entry lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartupLocation {
    /// HKEY_CURRENT_USER Run key (no admin).
    CurrentUserRun,
    /// HKEY_LOCAL_MACHINE Run key (admin).
    MachineRun,
    /// Per-user Startup folder.
    UserStartupFolder,
}

/// One program that starts with Windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupEntry {
    /// Stable key: location + entry name.
    pub id: String,
    pub name: String,
    pub command: String,
    pub location: StartupLocation,
    pub enabled: bool,
    pub requires_admin: bool,
}

/// Time range for history queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryRange {
    FiveMinutes,
    FifteenMinutes,
    OneHour,
    OneDay,
    OneMonth,
    OneYear,
}

impl HistoryRange {
    pub fn duration_ms(self) -> i64 {
        match self {
            Self::FiveMinutes => 5 * 60 * 1000,
            Self::FifteenMinutes => 15 * 60 * 1000,
            Self::OneHour => 60 * 60 * 1000,
            Self::OneDay => 24 * 60 * 60 * 1000,
            Self::OneMonth => 30 * 24 * 60 * 60 * 1000,
            Self::OneYear => 365 * 24 * 60 * 60 * 1000,
        }
    }
}

/// How strongly a debloat item is recommended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Recommendation {
    /// Safe to apply; still needs explicit user confirmation.
    Safe,
    /// Read the description and preview carefully before applying.
    Review,
    /// Never selected by default and requires typed confirmation.
    Danger,
}

/// What kind of change a debloat item makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeKind {
    /// A per-user registry value change (reversible from backup).
    Registry,
    /// Removes a per-user Appx package. Downloaded packages cannot be restored automatically.
    Appx,
    /// Disables Windows scheduled tasks (previous state backed up, reversible).
    ScheduledTask,
}

/// A conservative, reversible customization item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatItem {
    pub id: String,
    pub category: String,
    pub name: String,
    pub description: String,
    pub recommendation: Recommendation,
    pub privilege: Privilege,
    pub kind: ChangeKind,
    /// Registry path or package family name this item affects.
    pub target: String,
    /// Whether Windows 11 is required (false means 10 and 11).
    pub windows11_only: bool,
    /// Items sharing a choice group are alternatives (Alt+Tab shows 3, 5 or
    /// 20 tabs): pick at most one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<String>,
}

/// The exact registry change an item will make.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryChange {
    /// The debloat item this change belongs to (one item can change many values).
    pub item_id: String,
    pub key: String,
    pub value_name: String,
    /// Desired value: `dword:0`, `string:...`, `binary:...`, `delete` (remove
    /// the value) or `deleteKey` (remove the whole key).
    pub value: String,
}

/// A plan containing only items the user explicitly selected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatPlan {
    pub plan_id: String,
    pub items: Vec<DebloatItem>,
    pub changes: Vec<RegistryChange>,
    pub created_at_ms: i64,
}

/// Result of applying one debloat item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatReceipt {
    pub item_id: String,
    pub applied: bool,
    pub detail: String,
}

/// Outcome of applying a debloat plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatReport {
    pub plan_id: String,
    pub receipts: Vec<DebloatReceipt>,
    pub applied_count: usize,
    pub failed_count: usize,
}

/// One saved original registry value, used by Revert.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatBackup {
    pub id: String,
    pub item_id: String,
    pub applied_at_ms: i64,
    pub key: String,
    pub value_name: String,
    /// Original value serialized as a string (with a `dword:` / `string:` type prefix).
    pub original: Option<String>,
}

/// Which release stream the updater follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    Stable,
    Beta,
    Off,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_metric_serialises_with_reason() {
        let metric: Metric<f32> = Metric::unavailable("no sensor");
        let json = serde_json::to_string(&metric).unwrap();
        assert!(json.contains("\"state\":\"unavailable\""));
        assert!(json.contains("no sensor"));
        assert!(!metric.is_available());
    }

    #[test]
    fn available_metric_round_trips() {
        let metric: Metric<u32> = Metric::available(7);
        let json = serde_json::to_string(&metric).unwrap();
        let decoded: Metric<u32> = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, Metric::available(7));
    }

    #[test]
    fn disk_health_thresholds() {
        assert_eq!(DiskHealth::from_wear(100), DiskHealth::Good);
        assert!(matches!(
            DiskHealth::from_wear(20),
            DiskHealth::Warning { .. }
        ));
        assert!(matches!(
            DiskHealth::from_wear(5),
            DiskHealth::Critical { .. }
        ));
    }

    #[test]
    fn map_preserves_unavailable_reason() {
        let metric: Metric<u32> = Metric::unavailable("requires admin");
        let mapped = metric.map(|v| v as f64);
        assert_eq!(mapped, Metric::unavailable("requires admin"));
    }

    #[test]
    fn sample_reduces_snapshot() {
        let snapshot = SystemSnapshot {
            captured_at_ms: 42,
            cpu: CpuSnapshot {
                name: "CPU".into(),
                usage_percent: 12.5,
                cores: 8,
                temperature_c: Metric::unavailable("no sensor"),
                package_watts: Metric::unavailable("no sensor"),
                per_core: vec![10.0, 15.0],
                clock_mhz: Metric::unavailable("no sensor"),
            },
            gpu: GpuSnapshot {
                name: "GPU".into(),
                usage_percent: Metric::available(30.0),
                temperature_c: Metric::unavailable("no sensor"),
                power_watts: Metric::unavailable("no sensor"),
                memory_used_mb: Metric::unavailable("no sensor"),
                memory_total_mb: Metric::unavailable("no sensor"),
                core_clock_mhz: Metric::unavailable("no sensor"),
                memory_clock_mhz: Metric::unavailable("no sensor"),
                fan_percent: Metric::unavailable("no sensor"),
            },
            memory: MemorySnapshot {
                used_mb: 4000,
                total_mb: 8000,
                usage_percent: 50.0,
                swap_used_mb: 0,
                swap_total_mb: 0,
            },
            network: NetworkSnapshot {
                interface_name: "Ethernet".into(),
                rx_bytes_per_sec: 100,
                tx_bytes_per_sec: 50,
                total_rx_bytes: 1000,
                total_tx_bytes: 500,
            },
            disk: DiskIoSnapshot::default(),
            uptime_seconds: 123,
            frame_rate: Metric::unavailable("no sensor"),
        };
        let sample = MetricSample::from_snapshot(&snapshot);
        assert_eq!(sample.cpu_percent, 12.5);
        assert_eq!(sample.gpu_percent, Some(30.0));
        assert_eq!(sample.rx_bytes_per_sec, 100);
    }
}
