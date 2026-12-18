// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Windows services through the Service Control Manager.

use serde::{Deserialize, Serialize};

/// Services Windows needs to boot, sign in, network or stay secure.
/// Stopping or changing them is refused outright.
const PROTECTED: &[&str] = &[
    "rpcss",
    "rpceptmapper",
    "dcomlaunch",
    "lsm",
    "samss",
    "plugplay",
    "power",
    "profsvc",
    "bfe",
    "mpssvc",
    "windefend",
    "wdnissvc",
    "securityhealthservice",
    "eventlog",
    "cryptsvc",
    "dhcp",
    "dnscache",
    "nsi",
    "brokerinfrastructure",
    "coremessagingregistrar",
    "gpsvc",
    "systemeventsbroker",
    "timebrokersvc",
    "usermanager",
    "schedule",
    "staterepository",
    "trustedinstaller",
    "winmgmt",
    "lanmanworkstation",
    "audioendpointbuilder",
    "keyiso",
    "vaultsvc",
    "netprofm",
    "wlansvc",
    "appinfo",
    "msiserver",
    "sens",
    "shellhwdetection",
];

pub fn is_protected(name: &str) -> bool {
    PROTECTED.contains(&name.to_ascii_lowercase().as_str())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ServiceState {
    Running,
    Stopped,
    StartPending,
    StopPending,
    Paused,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartType {
    Automatic,
    Delayed,
    Manual,
    Disabled,
    /// Driver-level start types; shown but never changed here.
    Boot,
    System,
}

impl StartType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Delayed => "Automatic (delayed)",
            Self::Manual => "Manual",
            Self::Disabled => "Disabled",
            Self::Boot => "Boot",
            Self::System => "System",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceInfo {
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub state: ServiceState,
    pub start_type: StartType,
    pub pid: Option<u32>,
    pub can_stop: bool,
    pub protected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ServiceAction {
    Start,
    Stop,
    Restart,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use windows_sys::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_MORE_DATA, ERROR_SERVICE_ALREADY_RUNNING,
        ERROR_SERVICE_NOT_ACTIVE, GetLastError,
    };
    use windows_sys::Win32::System::Services::*;
    use windows_sys::core::PWSTR;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// # Safety
    /// `ptr` must be null or point at a NUL-terminated UTF-16 string.
    unsafe fn read(ptr: PWSTR) -> String {
        if ptr.is_null() {
            return String::new();
        }
        let mut len = 0;
        // SAFETY: caller guarantees NUL termination.
        while unsafe { *ptr.add(len) } != 0 {
            len += 1;
        }
        // SAFETY: `len` units were just read.
        String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len) })
    }

    fn last_error(context: &str) -> String {
        // SAFETY: plain thread-local read.
        let code = unsafe { GetLastError() };
        if code == ERROR_ACCESS_DENIED {
            format!("{context}: needs administrator rights. Restart the utility as administrator.")
        } else {
            format!("{context} (Windows error {code})")
        }
    }

    /// Owns an SC_HANDLE and closes it on drop.
    struct Handle(SC_HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle was returned by the SCM and is closed once.
            unsafe { CloseServiceHandle(self.0) };
        }
    }

    fn manager(access: u32) -> Result<Handle, String> {
        // SAFETY: null machine/database names mean the local SCM.
        let handle = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), access) };
        if handle.is_null() {
            Err(last_error("Couldn't open the service manager"))
        } else {
            Ok(Handle(handle))
        }
    }

    fn open(scm: &Handle, name: &str, access: u32) -> Result<Handle, String> {
        let name = wide(name);
        // SAFETY: the name is NUL-terminated and outlives the call.
        let handle = unsafe { OpenServiceW(scm.0, name.as_ptr(), access) };
        if handle.is_null() {
            Err(last_error("Couldn't open the service"))
        } else {
            Ok(Handle(handle))
        }
    }

    /// Reads a variable-size QueryServiceConfig2W block.
    fn config2(service: &Handle, level: u32) -> Option<Vec<u8>> {
        let mut needed = 0u32;
        // SAFETY: a zero-size probe to learn the buffer size.
        unsafe { QueryServiceConfig2W(service.0, level, std::ptr::null_mut(), 0, &mut needed) };
        if needed == 0 {
            return None;
        }
        // u64 backing keeps the buffer aligned for the structs read from it.
        let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
        // SAFETY: the buffer is at least `needed` bytes.
        let ok = unsafe {
            QueryServiceConfig2W(
                service.0,
                level,
                buffer.as_mut_ptr().cast(),
                needed,
                &mut needed,
            )
        };
        (ok != 0).then(|| {
            // SAFETY: reinterpreting the initialised u64 buffer as bytes.
            unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), buffer.len() * 8) }
                .to_vec()
        })
    }

    fn start_type(service: &Handle) -> StartType {
        let mut needed = 0u32;
        // SAFETY: size probe, then a properly sized and aligned buffer.
        unsafe { QueryServiceConfigW(service.0, std::ptr::null_mut(), 0, &mut needed) };
        let mut buffer = vec![0u64; (needed as usize).div_ceil(8).max(8)];
        let config = buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
        let ok = unsafe {
            QueryServiceConfigW(service.0, config, (buffer.len() * 8) as u32, &mut needed)
        };
        if ok == 0 {
            return StartType::Manual;
        }
        // SAFETY: the call filled the struct.
        let raw = unsafe { (*config).dwStartType };
        match raw {
            SERVICE_AUTO_START => {
                let delayed = config2(service, SERVICE_CONFIG_DELAYED_AUTO_START_INFO)
                    // SAFETY: the buffer holds a SERVICE_DELAYED_AUTO_START_INFO.
                    .map(|bytes| unsafe { (*bytes.as_ptr().cast::<SERVICE_DELAYED_AUTO_START_INFO>()).fDelayedAutostart } != 0)
                    .unwrap_or(false);
                if delayed {
                    StartType::Delayed
                } else {
                    StartType::Automatic
                }
            }
            SERVICE_DEMAND_START => StartType::Manual,
            SERVICE_DISABLED => StartType::Disabled,
            SERVICE_BOOT_START => StartType::Boot,
            _ => StartType::System,
        }
    }

    fn description(service: &Handle) -> String {
        config2(service, SERVICE_CONFIG_DESCRIPTION)
            // SAFETY: the buffer holds a SERVICE_DESCRIPTIONW whose string
            // lives inside the same buffer.
            .map(|bytes| unsafe {
                read((*bytes.as_ptr().cast::<SERVICE_DESCRIPTIONW>()).lpDescription)
            })
            .unwrap_or_default()
    }

    fn state_of(raw: u32) -> ServiceState {
        match raw {
            SERVICE_RUNNING => ServiceState::Running,
            SERVICE_STOPPED => ServiceState::Stopped,
            SERVICE_START_PENDING => ServiceState::StartPending,
            SERVICE_STOP_PENDING => ServiceState::StopPending,
            SERVICE_PAUSED => ServiceState::Paused,
            _ => ServiceState::Other,
        }
    }

    pub fn list() -> Result<Vec<ServiceInfo>, String> {
        let scm = manager(SC_MANAGER_ENUMERATE_SERVICE | SC_MANAGER_CONNECT)?;
        let mut needed = 0u32;
        let mut count = 0u32;
        let mut resume = 0u32;
        let mut services = Vec::new();
        let mut buffer: Vec<u64> = vec![0; 32 * 1024];
        loop {
            // SAFETY: the buffer size is passed exactly; results are read
            // only up to `count` entries.
            let ok = unsafe {
                EnumServicesStatusExW(
                    scm.0,
                    SC_ENUM_PROCESS_INFO,
                    SERVICE_WIN32,
                    SERVICE_STATE_ALL,
                    buffer.as_mut_ptr().cast(),
                    (buffer.len() * 8) as u32,
                    &mut needed,
                    &mut count,
                    &mut resume,
                    std::ptr::null(),
                )
            };
            let more = ok == 0 && unsafe { GetLastError() } == ERROR_MORE_DATA;
            if ok == 0 && !more {
                return Err(last_error("Couldn't list services"));
            }
            let entries = buffer.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>();
            for index in 0..count as usize {
                // SAFETY: `count` entries were written to the buffer.
                let entry = unsafe { &*entries.add(index) };
                let name = unsafe { read(entry.lpServiceName) };
                let display_name = unsafe { read(entry.lpDisplayName) };
                let status = entry.ServiceStatusProcess;
                let (start, desc) = match open(&scm, &name, SERVICE_QUERY_CONFIG) {
                    Ok(handle) => (start_type(&handle), description(&handle)),
                    Err(_) => (StartType::Manual, String::new()),
                };
                services.push(ServiceInfo {
                    protected: is_protected(&name),
                    name,
                    display_name,
                    description: desc,
                    state: state_of(status.dwCurrentState),
                    start_type: start,
                    pid: (status.dwProcessId != 0).then_some(status.dwProcessId),
                    can_stop: status.dwControlsAccepted & SERVICE_ACCEPT_STOP != 0,
                });
            }
            if !more {
                break;
            }
            buffer = vec![0; (needed as usize).div_ceil(8).max(buffer.len())];
        }
        services.sort_by(|a, b| {
            a.display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase())
        });
        Ok(services)
    }

    fn current_state(service: &Handle) -> u32 {
        let mut status = SERVICE_STATUS_PROCESS::default();
        let mut needed = 0u32;
        // SAFETY: the struct is the exact size requested.
        unsafe {
            QueryServiceStatusEx(
                service.0,
                SC_STATUS_PROCESS_INFO,
                (&mut status as *mut SERVICE_STATUS_PROCESS).cast(),
                std::mem::size_of::<SERVICE_STATUS_PROCESS>() as u32,
                &mut needed,
            )
        };
        status.dwCurrentState
    }

    fn wait_for(service: &Handle, wanted: u32) -> bool {
        for _ in 0..60 {
            if current_state(service) == wanted {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        false
    }

    pub fn control(name: &str, action: ServiceAction) -> Result<(), String> {
        let scm = manager(SC_MANAGER_CONNECT)?;
        let service = open(
            &scm,
            name,
            SERVICE_START | SERVICE_STOP | SERVICE_QUERY_STATUS,
        )?;
        if matches!(action, ServiceAction::Stop | ServiceAction::Restart) {
            let mut status = SERVICE_STATUS::default();
            // SAFETY: valid handle and status out-param.
            let ok = unsafe { ControlService(service.0, SERVICE_CONTROL_STOP, &mut status) };
            if ok == 0 && unsafe { GetLastError() } != ERROR_SERVICE_NOT_ACTIVE {
                return Err(last_error("Couldn't stop the service"));
            }
            if !wait_for(&service, SERVICE_STOPPED) {
                return Err("The service didn't stop within 15 seconds.".to_owned());
            }
        }
        if matches!(action, ServiceAction::Start | ServiceAction::Restart) {
            // SAFETY: no arguments are passed.
            let ok = unsafe { StartServiceW(service.0, 0, std::ptr::null()) };
            if ok == 0 && unsafe { GetLastError() } != ERROR_SERVICE_ALREADY_RUNNING {
                return Err(last_error("Couldn't start the service"));
            }
            wait_for(&service, SERVICE_RUNNING);
        }
        Ok(())
    }

    pub fn read_start_type(name: &str) -> Result<StartType, String> {
        let scm = manager(SC_MANAGER_CONNECT)?;
        let service = open(&scm, name, SERVICE_QUERY_CONFIG)?;
        Ok(start_type(&service))
    }

    pub fn set_start_type(name: &str, start: StartType) -> Result<(), String> {
        let raw = match start {
            StartType::Automatic | StartType::Delayed => SERVICE_AUTO_START,
            StartType::Manual => SERVICE_DEMAND_START,
            StartType::Disabled => SERVICE_DISABLED,
            StartType::Boot | StartType::System => {
                return Err("Driver start types can't be set here.".to_owned());
            }
        };
        let scm = manager(SC_MANAGER_CONNECT)?;
        let service = open(&scm, name, SERVICE_CHANGE_CONFIG | SERVICE_QUERY_CONFIG)?;
        // SAFETY: SERVICE_NO_CHANGE and nulls leave every other field alone.
        let ok = unsafe {
            ChangeServiceConfigW(
                service.0,
                SERVICE_NO_CHANGE,
                raw,
                SERVICE_NO_CHANGE,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        if ok == 0 {
            return Err(last_error("Couldn't change the start type"));
        }
        if raw == SERVICE_AUTO_START {
            let info = SERVICE_DELAYED_AUTO_START_INFO {
                fDelayedAutostart: i32::from(start == StartType::Delayed),
            };
            // SAFETY: the struct matches the info level.
            unsafe {
                ChangeServiceConfig2W(
                    service.0,
                    SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
                    (&info as *const SERVICE_DELAYED_AUTO_START_INFO).cast(),
                )
            };
        }
        Ok(())
    }
}

#[cfg(windows)]
pub use imp::{list, read_start_type};

/// Starts, stops or restarts a service. Refused for protected services.
#[cfg(windows)]
pub fn control(name: &str, action: ServiceAction) -> Result<(), String> {
    if is_protected(name) && action != ServiceAction::Start {
        return Err(format!(
            "{name} is protected: Windows needs it to run safely."
        ));
    }
    imp::control(name, action)
}

/// Changes a service's start type. Refused for protected services.
#[cfg(windows)]
pub fn set_start_type(name: &str, start: StartType) -> Result<(), String> {
    if is_protected(name) {
        return Err(format!(
            "{name} is protected: Windows needs it to run safely."
        ));
    }
    imp::set_start_type(name, start)
}

#[cfg(not(windows))]
pub fn list() -> Result<Vec<ServiceInfo>, String> {
    Ok(Vec::new())
}
#[cfg(not(windows))]
pub fn read_start_type(_name: &str) -> Result<StartType, String> {
    Err("only supported on Windows".to_owned())
}
#[cfg(not(windows))]
pub fn control(_name: &str, _action: ServiceAction) -> Result<(), String> {
    Err("only supported on Windows".to_owned())
}
#[cfg(not(windows))]
pub fn set_start_type(_name: &str, _start: StartType) -> Result<(), String> {
    Err("only supported on Windows".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_services_are_case_insensitive() {
        assert!(is_protected("RpcSs"));
        assert!(is_protected("WinDefend"));
        assert!(!is_protected("DiagTrack"));
    }

    #[test]
    fn protected_services_refuse_changes() {
        assert!(set_start_type("RpcSs", StartType::Disabled).is_err());
        assert!(control("EventLog", ServiceAction::Stop).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn lists_real_services_with_start_types() {
        let services = list().unwrap();
        assert!(services.len() > 20);
        let rpc = services
            .iter()
            .find(|service| service.name.eq_ignore_ascii_case("RpcSs"))
            .unwrap();
        assert!(rpc.protected);
        assert_eq!(rpc.state, ServiceState::Running);
    }
}
