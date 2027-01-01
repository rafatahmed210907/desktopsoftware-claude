// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Hot-fix tools: no sound, network failure, device errors, ghost devices
//! and display resolution. Each fix reports every step it ran.
//! All of them except the read-only checks need administrator rights.

use serde::{Deserialize, Serialize};

use crate::{DeviceDriver, DriverCategory, problems, run_hidden};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FixStep {
    pub label: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FixReport {
    pub title: String,
    pub steps: Vec<FixStep>,
    pub restart_recommended: bool,
    /// Category worth checking for driver updates afterwards.
    pub suggest_update: Option<DriverCategory>,
}

impl FixReport {
    fn new(title: &str) -> Self {
        Self {
            title: title.into(),
            steps: Vec::new(),
            restart_recommended: false,
            suggest_update: None,
        }
    }

    pub fn ok(&self) -> bool {
        self.steps.iter().all(|step| step.ok)
    }

    fn run(&mut self, label: &str, program: &str, args: &[&str]) -> bool {
        let (ok, detail) = match run_hidden(program, args) {
            Ok(output) if output.success => (true, "Done.".to_owned()),
            Ok(output) => {
                let text = if output.stdout.trim().is_empty() {
                    output.stderr
                } else {
                    output.stdout
                };
                (
                    false,
                    text.lines()
                        .rev()
                        .find(|line| !line.trim().is_empty())
                        .unwrap_or("Failed.")
                        .trim()
                        .to_owned(),
                )
            }
            Err(error) => (false, error.to_string()),
        };
        self.steps.push(FixStep {
            label: label.into(),
            ok,
            detail,
        });
        ok
    }
}

/// Restarts devices of `category` that report a problem.
fn restart_problem_devices(
    report: &mut FixReport,
    devices: &[DeviceDriver],
    category: DriverCategory,
) {
    let broken: Vec<&DeviceDriver> = devices
        .iter()
        .filter(|device| {
            device.category == category
                && device.problem_code != 0
                && device.problem_code != problems::DISABLED
        })
        .collect();
    if broken.is_empty() {
        report.steps.push(FixStep {
            label: "Check devices".into(),
            ok: true,
            detail: "No devices in this category report a problem.".into(),
        });
    }
    for device in broken {
        report.run(
            &format!("Restart {}", device.name),
            "pnputil.exe",
            &["/restart-device", &device.device_id],
        );
    }
}

/// Restarts the audio services and any audio device with an error.
pub fn fix_no_sound(devices: &[DeviceDriver]) -> FixReport {
    let mut report = FixReport::new("Fix no sound");
    // Stopping the endpoint builder also stops Windows Audio (/y).
    report.run(
        "Stop audio services",
        "net.exe",
        &["stop", "AudioEndpointBuilder", "/y"],
    );
    report.run(
        "Start Audio Endpoint Builder",
        "net.exe",
        &["start", "AudioEndpointBuilder"],
    );
    report.run("Start Windows Audio", "net.exe", &["start", "Audiosrv"]);
    restart_problem_devices(&mut report, devices, DriverCategory::Audio);
    report.suggest_update = Some(DriverCategory::Audio);
    report
}

/// What [`fix_network`] does only when it is asked to.
#[derive(Debug, Clone, Default)]
pub struct NetworkExtras {
    /// Take away the proxy of Windows services (WinHTTP).
    pub proxy: bool,
    /// Reset the rules of the firewall, after saving them to this file.
    pub firewall: Option<std::path::PathBuf>,
}

/// Flushes DNS, resets Winsock and TCP/IP, restarts broken adapters.
pub fn fix_network(devices: &[DeviceDriver], extras: &NetworkExtras) -> FixReport {
    let mut report = FixReport::new("Fix network failure");
    report.run("Flush DNS cache", "ipconfig.exe", &["/flushdns"]);
    report.run("Reset Winsock", "netsh.exe", &["winsock", "reset"]);
    report.run("Reset TCP/IP", "netsh.exe", &["int", "ip", "reset"]);
    if extras.proxy {
        report.run(
            "Reset the WinHTTP proxy",
            "netsh.exe",
            &["winhttp", "reset", "proxy"],
        );
    }
    if let Some(backup) = &extras.firewall {
        let file = backup.to_string_lossy();
        let saved = report.run(
            "Back up the firewall rules",
            "netsh.exe",
            &["advfirewall", "export", &file],
        );
        // Without a backup the rules of the user would be lost.
        if saved && backup.is_file() {
            report.run(
                "Reset the firewall rules",
                "netsh.exe",
                &["advfirewall", "reset"],
            );
        } else {
            report.steps.push(FixStep {
                label: "Reset the firewall rules".into(),
                ok: false,
                detail: "Left as they are, because they could not be backed up.".into(),
            });
        }
    }
    restart_problem_devices(&mut report, devices, DriverCategory::Network);
    report.restart_recommended = true;
    report.suggest_update = Some(DriverCategory::Network);
    report
}

/// Brings back the firewall rules from such a backup.
pub fn restore_firewall(backup: &std::path::Path) -> Result<(), String> {
    let mut report = FixReport::new("Restore the firewall rules");
    let file = backup.to_string_lossy();
    if report.run(
        "Restore the firewall rules",
        "netsh.exe",
        &["advfirewall", "import", &file],
    ) {
        Ok(())
    } else {
        Err(report.steps.remove(0).detail)
    }
}

/// Restarts one device (e.g. after an error).
pub fn restart_device(device_id: &str) -> FixReport {
    let mut report = FixReport::new("Restart device");
    report.run(
        "Restart device",
        "pnputil.exe",
        &["/restart-device", device_id],
    );
    report
}

/// Asks Windows to detect hardware changes, like Device Manager's
/// "Scan for hardware changes".
pub fn rescan_devices() -> FixReport {
    let mut report = FixReport::new("Scan for hardware changes");
    report.run(
        "Scan for hardware changes",
        "pnputil.exe",
        &["/scan-devices"],
    );
    report
}

/// A device that is remembered but not connected.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GhostDevice {
    pub device_id: String,
    pub name: String,
    pub class: String,
    pub category: DriverCategory,
}

/// Lists disconnected ("ghost") devices: old USB sticks, previous GPUs,
/// virtual adapters from uninstalled software, ...
///
/// WMI only reports present devices, so this enumerates every device node
/// with SetupAPI (like Device Manager's "Show hidden devices") and keeps
/// the ones the Configuration Manager says are not present.
#[cfg(windows)]
pub fn ghost_devices() -> Result<Vec<GhostDevice>, String> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        CM_DEVNODE_STATUS_FLAGS, CM_Get_DevNode_Status, CM_PROB, CR_NO_SUCH_DEVINST,
        DIGCF_ALLCLASSES, HDEVINFO, SETUP_DI_REGISTRY_PROPERTY, SP_DEVINFO_DATA, SPDRP_CLASS,
        SPDRP_DEVICEDESC, SPDRP_FRIENDLYNAME, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo,
        SetupDiGetClassDevsW, SetupDiGetDeviceInstanceIdW, SetupDiGetDeviceRegistryPropertyW,
    };
    use windows::core::PCWSTR;

    fn wide_to_string(buffer: &[u16]) -> String {
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        String::from_utf16_lossy(&buffer[..end])
    }

    unsafe fn property(
        set: HDEVINFO,
        data: &SP_DEVINFO_DATA,
        key: SETUP_DI_REGISTRY_PROPERTY,
    ) -> Option<String> {
        let mut bytes = vec![0u8; 1024];
        unsafe {
            SetupDiGetDeviceRegistryPropertyW(set, data, key, None, Some(&mut bytes), None).ok()?
        };
        let wide: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        Some(wide_to_string(&wide)).filter(|text| !text.is_empty())
    }

    let mut ghosts = Vec::new();
    unsafe {
        let set = SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES)
            .map_err(|error| format!("Could not list devices: {error}"))?;
        let mut index = 0;
        loop {
            let mut data = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInfo(set, index, &mut data).is_err() {
                break;
            }
            index += 1;

            let mut status = CM_DEVNODE_STATUS_FLAGS::default();
            let mut problem = CM_PROB::default();
            if CM_Get_DevNode_Status(&mut status, &mut problem, data.DevInst, 0)
                != CR_NO_SUCH_DEVINST
            {
                continue; // present
            }
            let mut id = [0u16; 512];
            if SetupDiGetDeviceInstanceIdW(set, &data, Some(&mut id), None).is_err() {
                continue;
            }
            let device_id = wide_to_string(&id);
            let class = property(set, &data, SPDRP_CLASS).unwrap_or_default();
            if crate::inventory::is_noise(&device_id, &class) {
                continue;
            }
            let name = property(set, &data, SPDRP_FRIENDLYNAME)
                .or_else(|| property(set, &data, SPDRP_DEVICEDESC))
                .unwrap_or_else(|| device_id.clone());
            ghosts.push(GhostDevice {
                category: DriverCategory::from_class(&class),
                name,
                class,
                device_id,
            });
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    ghosts.sort_by(|a, b| {
        a.category
            .cmp_key()
            .cmp(&b.category.cmp_key())
            .then(a.name.cmp(&b.name))
    });
    Ok(ghosts)
}

#[cfg(not(windows))]
pub fn ghost_devices() -> Result<Vec<GhostDevice>, String> {
    Ok(Vec::new())
}

/// Removes the given ghost devices. They come back if reconnected.
pub fn remove_devices(device_ids: &[String]) -> FixReport {
    let mut report = FixReport::new("Clean invalid device data");
    for id in device_ids {
        report.run(
            &format!("Remove {id}"),
            "pnputil.exe",
            &["/remove-device", id],
        );
    }
    report
}

/// Display adapter health for the "Fix bad resolution" tool.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayStatus {
    pub adapters: Vec<String>,
    /// True when Windows is using the Microsoft Basic Display Adapter,
    /// i.e. no real GPU driver is installed.
    pub basic_driver: bool,
    pub problems: Vec<String>,
}

/// The driver Windows has for any screen. Its name comes in Windows' language.
const BASIC_DISPLAY_INF: &str = "display.inf";

pub fn display_status(devices: &[DeviceDriver]) -> DisplayStatus {
    let display: Vec<&DeviceDriver> = devices
        .iter()
        .filter(|device| device.category == DriverCategory::Display)
        .collect();
    DisplayStatus {
        adapters: display
            .iter()
            .map(|device| format!("{} ({})", device.name, device.version))
            .collect(),
        basic_driver: display
            .iter()
            .any(|device| device.inf.eq_ignore_ascii_case(BASIC_DISPLAY_INF)),
        problems: display
            .iter()
            .filter_map(|device| {
                device
                    .problem
                    .as_ref()
                    .map(|problem| format!("{}: {problem}", device.name))
            })
            .collect(),
    }
}

/// Plain-text driver report for "System information > Export".
pub fn driver_report_text(devices: &[DeviceDriver]) -> String {
    let mut text = format!("{} - driver report\r\n\r\n", core_model::APP_NAME);
    for device in devices {
        text.push_str(&format!(
            "{} [{:?}]\r\n  Driver: {} {} ({})\r\n  Provider: {}  INF: {}  Signed: {}\r\n  Status: {}\r\n\r\n",
            device.name,
            device.category,
            device.version,
            device.date.as_deref().unwrap_or("-"),
            device.class,
            device.provider,
            device.inf,
            if device.signed { "yes" } else { "no" },
            device.problem.as_deref().unwrap_or("Working"),
        ));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_graphics_driver_is_seen_in_any_language() {
        let with = |name: &str, inf: &str| {
            let mut device = crate::test_device("PCI\\VEN_10DE&DEV_2786", "", 0);
            device.category = DriverCategory::Display;
            device.name = name.to_owned();
            device.inf = inf.to_owned();
            display_status(&[device]).basic_driver
        };
        assert!(with("Microsoft Basic Display Adapter", "display.inf"));
        assert!(with("Microsoft 기본 디스플레이 어댑터", "display.inf"));
        assert!(!with("NVIDIA GeForce RTX 4070", "oem12.inf"));
    }
}
