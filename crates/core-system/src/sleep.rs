// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Hibernation, the tasks that may wake the PC, and how worn the battery is.

use serde::Serialize;

use crate::os::{console_text, hidden_command, windows_tool};

fn powercfg(args: &[&str]) -> Result<(), String> {
    let output = hidden_command(windows_tool("powercfg"))
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    let said = [output.stderr, output.stdout]
        .iter()
        .map(|text| console_text(text).trim().to_owned())
        .find(|text| !text.is_empty());
    Err(said.unwrap_or_else(|| format!("powercfg failed with {}", output.status)))
}

// -- Hibernation -------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hibernation {
    /// Whether this PC can hibernate at all.
    pub supported: bool,
    pub on: bool,
    /// How much `hiberfil.sys` takes.
    pub file_bytes: u64,
    /// Fast Startup is built on it, and goes with it.
    pub fast_startup: bool,
    /// Whether Hibernate stands in the power menu.
    pub in_menu: bool,
}

#[cfg(windows)]
const MENU: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FlyoutMenuSettings";

#[cfg(windows)]
pub fn hibernation() -> Hibernation {
    use windows_sys::Win32::System::Power::{GetPwrCapabilities, SYSTEM_POWER_CAPABILITIES};
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;
    let number = |key: &str, name: &str| {
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(key)
            .and_then(|key| key.get_value::<u32, _>(name))
            .ok()
    };
    // SAFETY: a plain structure that the call fills in.
    let (known, can) = unsafe {
        let mut can: SYSTEM_POWER_CAPABILITIES = std::mem::zeroed();
        (GetPwrCapabilities(&mut can), can)
    };
    let on = number(
        r"SYSTEM\CurrentControlSet\Control\Power",
        "HibernateEnabled",
    )
    .is_some_and(|value| value != 0);
    let fast = number(
        r"SYSTEM\CurrentControlSet\Control\Session Manager\Power",
        "HiberbootEnabled",
    );
    Hibernation {
        supported: known != 0 && can.SystemS4 != 0,
        on,
        file_bytes: hibernation_file(),
        fast_startup: on && fast.is_none_or(|value| value != 0),
        in_menu: number(MENU, "ShowHibernateOption").is_some_and(|value| value != 0),
    }
}

/// Windows holds the file open, so only the folder can tell its size.
#[cfg(windows)]
fn hibernation_file() -> u64 {
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    std::fs::read_dir(format!("{drive}\\"))
        .into_iter()
        .flatten()
        .flatten()
        .find(|entry| entry.file_name().eq_ignore_ascii_case("hiberfil.sys"))
        .and_then(|entry| entry.metadata().ok())
        .map_or(0, |file| file.len())
}

pub fn set_hibernation(on: bool) -> Result<(), String> {
    powercfg(&["/hibernate", if on { "on" } else { "off" }])
}

#[cfg(windows)]
pub fn show_hibernate(on: bool) -> Result<(), String> {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .create_subkey(MENU)
        .and_then(|(key, _)| key.set_value("ShowHibernateOption", &u32::from(on)))
        .map_err(|error| format!("Could not change the power menu: {error}"))
}

#[cfg(not(windows))]
pub fn hibernation() -> Hibernation {
    Hibernation {
        supported: false,
        on: false,
        file_bytes: 0,
        fast_startup: false,
        in_menu: false,
    }
}

#[cfg(not(windows))]
pub fn show_hibernate(_on: bool) -> Result<(), String> {
    Err("only supported on Windows".into())
}

// -- Tasks that wake the PC --------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WakeTask {
    /// Folder and name, such as `\Microsoft\Windows\Backup\Weekly`.
    pub path: String,
    pub name: String,
    /// Whether it may wake the PC.
    pub wakes: bool,
    /// Whether the task runs at all.
    pub enabled: bool,
}

/// Every scheduled task that may wake the PC, and those in `also`: the ones
/// that were switched off here must stay in the list.
#[cfg(windows)]
pub fn wake_tasks(also: Vec<String>) -> Result<Vec<WakeTask>, String> {
    tasks::on_its_own(move || tasks::list(&also))
}

#[cfg(windows)]
pub fn set_wakes(path: String, wakes: bool) -> Result<(), String> {
    tasks::on_its_own(move || tasks::set(&path, wakes))
}

#[cfg(not(windows))]
pub fn wake_tasks(_also: Vec<String>) -> Result<Vec<WakeTask>, String> {
    Ok(Vec::new())
}

#[cfg(not(windows))]
pub fn set_wakes(_path: String, _wakes: bool) -> Result<(), String> {
    Err("only supported on Windows".into())
}

#[cfg(windows)]
mod tasks {
    use windows::Win32::Foundation::VARIANT_BOOL;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    };
    use windows::Win32::System::TaskScheduler::{
        IRegisteredTask, ITaskFolder, ITaskService, TASK_ENUM_HIDDEN, TASK_UPDATE, TaskScheduler,
    };
    use windows::Win32::System::Variant::VARIANT;
    use windows::core::{BSTR, Result};

    use super::WakeTask;

    pub fn on_its_own<T: Send + 'static>(
        work: impl FnOnce() -> Result<T> + Send + 'static,
    ) -> std::result::Result<T, String> {
        std::thread::spawn(move || {
            // SAFETY: each start on this thread has its end.
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
            let done = work();
            unsafe { CoUninitialize() };
            done
        })
        .join()
        .map_err(|_| "The task scheduler did not answer.".to_owned())?
        .map_err(|error| match error.code().0 as u32 {
            0x8007_0005 => "Windows does not allow changing this task.".to_owned(),
            0x8007_052e | 0x8007_0569 => {
                "This task runs with a password. Change it in the Task Scheduler.".to_owned()
            }
            _ => error.message(),
        })
    }

    fn service() -> Result<ITaskService> {
        unsafe {
            let service: ITaskService =
                CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            let none = VARIANT::default();
            service.Connect(&none, &none, &none, &none)?;
            Ok(service)
        }
    }

    fn describe(task: &IRegisteredTask) -> Result<WakeTask> {
        unsafe {
            let mut wakes = VARIANT_BOOL::default();
            task.Definition()?.Settings()?.WakeToRun(&mut wakes)?;
            Ok(WakeTask {
                path: task.Path()?.to_string(),
                name: task.Name()?.to_string(),
                wakes: wakes.as_bool(),
                enabled: task.Enabled()?.as_bool(),
            })
        }
    }

    pub fn list(also: &[String]) -> Result<Vec<WakeTask>> {
        let service = service()?;
        let mut out = Vec::new();
        let mut folders: Vec<ITaskFolder> = vec![unsafe { service.GetFolder(&BSTR::from("\\"))? }];
        while let Some(folder) = folders.pop() {
            // Some folders are closed to everybody but Windows.
            unsafe {
                if let Ok(tasks) = folder.GetTasks(TASK_ENUM_HIDDEN.0) {
                    for index in 1..=tasks.Count().unwrap_or(0) {
                        let task = tasks
                            .get_Item(&VARIANT::from(index))
                            .and_then(|task| describe(&task));
                        out.extend(
                            task.ok()
                                .filter(|task| task.wakes || also.contains(&task.path)),
                        );
                    }
                }
                if let Ok(inner) = folder.GetFolders(0) {
                    for index in 1..=inner.Count().unwrap_or(0) {
                        folders.extend(inner.get_Item(&VARIANT::from(index)));
                    }
                }
            }
        }
        out.sort_by_key(|task| task.name.to_lowercase());
        Ok(out)
    }

    pub fn set(path: &str, wakes: bool) -> Result<()> {
        unsafe {
            let service = service()?;
            let root = service.GetFolder(&BSTR::from("\\"))?;
            let task = root.GetTask(&BSTR::from(path))?;
            let definition = task.Definition()?;
            definition.Settings()?.SetWakeToRun(wakes.into())?;
            let mut logon = Default::default();
            definition.Principal()?.LogonType(&mut logon)?;
            let none = VARIANT::default();
            root.RegisterTaskDefinition(
                &BSTR::from(path),
                &definition,
                TASK_UPDATE.0,
                &none,
                &none,
                logon,
                &none,
            )?;
            Ok(())
        }
    }
}

// -- Battery -----------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    pub name: String,
    /// In milliwatt hours: when it was new, and what it holds when full now.
    pub design: u32,
    pub full: u32,
    /// `None` when the battery doesn't count.
    pub cycles: Option<u32>,
}

/// What Windows knows about the batteries. Empty on a PC without one.
pub fn batteries() -> Result<Vec<Battery>, String> {
    if !crate::os::has_battery() {
        return Ok(Vec::new());
    }
    let file = std::env::temp_dir().join(format!("utility-battery-{}.xml", std::process::id()));
    let done = powercfg(&["/batteryreport", "/xml", "/output", &file.to_string_lossy()]);
    let text = std::fs::read(&file);
    let _ = std::fs::remove_file(&file);
    done?;
    let text = text.map_err(|error| error.to_string())?;
    Ok(parse_batteries(&String::from_utf8_lossy(&text)))
}

/// The whole report of Windows, as a page for the browser.
pub fn battery_page(folder: &std::path::Path) -> Result<std::path::PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let file = folder.join("battery-report.html");
    powercfg(&["/batteryreport", "/output", &file.to_string_lossy()])?;
    Ok(file)
}

fn parse_batteries(xml: &str) -> Vec<Battery> {
    let inside = |text: &str, tag: &str| -> Option<String> {
        let (_, rest) = text.split_once(&format!("<{tag}>"))?;
        let (value, _) = rest.split_once(&format!("</{tag}>"))?;
        Some(value.trim().to_owned())
    };
    xml.split("<Battery>")
        .skip(1)
        .filter_map(|part| {
            let part = part.split("</Battery>").next()?;
            let number = |tag: &str| inside(part, tag).and_then(|value| value.parse::<u32>().ok());
            let name = [inside(part, "Manufacturer"), inside(part, "Id")]
                .into_iter()
                .flatten()
                .filter(|word| !word.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            Some(Battery {
                name,
                design: number("DesignCapacity")?,
                full: number("FullChargeCapacity")?,
                cycles: number("CycleCount").filter(|count| *count > 0),
            })
        })
        .filter(|battery| battery.design > 0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_report_of_windows() {
        let xml = r"<BatteryReport><Batteries>
            <Battery><Id>DELL 1VX1H93</Id><Manufacturer>SMP</Manufacturer><SerialNumber>1</SerialNumber>
              <DesignCapacity>56000</DesignCapacity><FullChargeCapacity>41230</FullChargeCapacity><CycleCount>312</CycleCount></Battery>
            <Battery><Id>B</Id><Manufacturer></Manufacturer><DesignCapacity>30000</DesignCapacity>
              <FullChargeCapacity>30000</FullChargeCapacity><CycleCount>0</CycleCount></Battery>
            <Battery><Id>none</Id><DesignCapacity>0</DesignCapacity><FullChargeCapacity>0</FullChargeCapacity></Battery>
          </Batteries></BatteryReport>";
        let all = parse_batteries(xml);
        assert_eq!(all.len(), 2, "one without a capacity says nothing");
        assert_eq!(all[0].name, "SMP DELL 1VX1H93");
        assert_eq!((all[0].design, all[0].full), (56_000, 41_230));
        assert_eq!((all[0].cycles, all[1].cycles), (Some(312), None));
        assert!(parse_batteries("").is_empty());
    }

    /// Only reads.
    #[cfg(windows)]
    #[test]
    fn this_pc_answers() {
        let state = hibernation();
        assert!(state.on || !state.fast_startup);
        let tasks = wake_tasks(Vec::new()).expect("the task scheduler answers");
        assert!(
            tasks
                .iter()
                .all(|task| task.wakes && task.path.starts_with('\\'))
        );
    }
}
