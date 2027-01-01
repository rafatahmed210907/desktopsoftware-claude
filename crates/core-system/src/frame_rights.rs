// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! The right to count the frames of games without being an administrator.
//!
//! Windows tells about frames (ETW) only administrators and the members of
//! its group "Performance Log Users". An administrator puts the user into it
//! once; it counts from the next sign-in on. The group lets every program of
//! that user listen to such events, so it is never done without being asked
//! for, and taken back when the app is uninstalled.

/// Starts this program as administrator for one change: `on:` or `off:` and
/// the SID of the user.
const ARG: &str = "--frame-rights=";

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FrameRights {
    Off,
    /// Given, but Windows looks at it only when the user signs in.
    AfterSignIn,
    On,
}

pub fn state() -> FrameRights {
    let member = user().is_some_and(|sid| imp::is_member(&sid));
    match (member, imp::in_token()) {
        (true, true) => FrameRights::On,
        (true, false) => FrameRights::AfterSignIn,
        // Taken back, but still valid until the user signs out; or given by
        // way of another group.
        (false, _) => FrameRights::Off,
    }
}

fn user() -> Option<String> {
    crate::elevated_start::user_sid()
}

/// What an administrator can type to do the same. The group is named by its
/// number: its name is another one in every language.
pub fn command(on: bool) -> Option<String> {
    let verb = if on { "Add" } else { "Remove" };
    Some(format!(
        "{verb}-LocalGroupMember -SID S-1-5-32-559 -Member {}",
        user()?
    ))
}

/// Gives or takes the right. Windows asks the user first.
pub fn set(on: bool) -> Result<(), String> {
    let sid = user().ok_or("couldn't identify the signed-in user")?;
    if crate::elevation::is_elevated() {
        return change(on, &sid);
    }
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let state = if on { "on" } else { "off" };
    match crate::elevation::run_and_wait(&exe, &format!("{ARG}{state}:{sid}"))? {
        0 => Ok(()),
        code => Err(format!("Windows didn't change it (error {code}).")),
    }
}

/// Whether this app has put the user into the group.
pub fn given_by_us() -> bool {
    user().is_some_and(|sid| imp::marked(&sid))
}

/// The argument for an uninstaller that takes the right back.
pub fn take_back_argument() -> Option<String> {
    Some(format!("{ARG}off:{}", user()?))
}

/// In the copy started by [`set`]: does it, and says with which code to end.
pub fn answer_argument() -> Option<i32> {
    let wanted = std::env::args().find_map(|arg| parse(&arg))?;
    Some(match change(wanted.0, &wanted.1) {
        Ok(()) => 0,
        Err(_) => 1,
    })
}

/// Only people: never a group, a service or a built-in account.
fn parse(arg: &str) -> Option<(bool, String)> {
    let (state, sid) = arg.strip_prefix(ARG)?.split_once(':')?;
    let on = match state {
        "on" => true,
        "off" => false,
        _ => return None,
    };
    let person = sid.starts_with("S-1-5-21-") || sid.starts_with("S-1-12-1-");
    let numbers = sid.split('-').skip(1).all(|part| {
        !part.is_empty() && part.len() <= 15 && part.bytes().all(|b| b.is_ascii_digit())
    });
    (person && numbers).then(|| (on, sid.to_owned()))
}

fn change(on: bool, sid: &str) -> Result<(), String> {
    if on {
        if imp::is_member(sid) {
            return Ok(());
        }
        imp::change(true, sid)?;
        // So that only what we have given is taken back at the end.
        imp::mark(sid, true);
    } else {
        imp::change(false, sid)?;
        imp::mark(sid, false);
    }
    Ok(())
}

#[cfg(windows)]
mod imp {
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::{LocalFree, MAX_PATH};
    use windows_sys::Win32::NetworkManagement::NetManagement::{
        LOCALGROUP_MEMBERS_INFO_0, MAX_PREFERRED_LENGTH, NetApiBufferFree, NetLocalGroupAddMembers,
        NetLocalGroupDelMembers, NetLocalGroupGetMembers,
    };
    use windows_sys::Win32::Security::Authorization::ConvertStringSidToSidW;
    use windows_sys::Win32::Security::{
        CheckTokenMembership, EqualSid, LookupAccountSidW, PSID, SID_NAME_USE,
    };
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;

    /// "Performance Log Users".
    const GROUP: &str = "S-1-5-32-559";
    const KEY: &str = r"SOFTWARE\WindowsAllInOneUtility\FrameRights";
    const ALREADY_MEMBER: u32 = 1378;
    const NOT_A_MEMBER: u32 = 1377;

    struct Sid(PSID);
    impl Sid {
        fn of(text: &str) -> Option<Self> {
            let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
            let mut sid = null_mut();
            // SAFETY: zero-terminated; the result is freed in `drop`.
            let ok = unsafe { ConvertStringSidToSidW(wide.as_ptr(), &mut sid) };
            (ok != 0 && !sid.is_null()).then_some(Self(sid))
        }
    }
    impl Drop for Sid {
        fn drop(&mut self) {
            unsafe { LocalFree(self.0.cast()) };
        }
    }

    /// The name of the group in the language of this Windows.
    fn group_name() -> Option<Vec<u16>> {
        let group = Sid::of(GROUP)?;
        let (mut name, mut domain) = ([0u16; MAX_PATH as usize], [0u16; MAX_PATH as usize]);
        let (mut name_len, mut domain_len) = (name.len() as u32, domain.len() as u32);
        let mut kind: SID_NAME_USE = 0;
        // SAFETY: the lengths are those of the buffers.
        let ok = unsafe {
            LookupAccountSidW(
                null(),
                group.0,
                name.as_mut_ptr(),
                &mut name_len,
                domain.as_mut_ptr(),
                &mut domain_len,
                &mut kind,
            )
        };
        (ok != 0).then(|| {
            name[..name_len as usize]
                .iter()
                .copied()
                .chain([0])
                .collect()
        })
    }

    /// Does this process have it already?
    pub fn in_token() -> bool {
        let Some(group) = Sid::of(GROUP) else {
            return false;
        };
        let mut member = 0;
        let ok = unsafe { CheckTokenMembership(null_mut(), group.0, &mut member) };
        ok != 0 && member != 0
    }

    pub fn is_member(sid: &str) -> bool {
        let (Some(sid), Some(group)) = (Sid::of(sid), group_name()) else {
            return false;
        };
        let (mut buffer, mut read, mut total) = (null_mut::<u8>(), 0u32, 0u32);
        // SAFETY: on success `buffer` holds `read` entries until it is freed.
        unsafe {
            let status = NetLocalGroupGetMembers(
                null(),
                group.as_ptr(),
                0,
                &mut buffer,
                MAX_PREFERRED_LENGTH,
                &mut read,
                &mut total,
                null_mut(),
            );
            if status != 0 || buffer.is_null() {
                return false;
            }
            let all = std::slice::from_raw_parts(
                buffer.cast::<LOCALGROUP_MEMBERS_INFO_0>(),
                read as usize,
            );
            let found = all
                .iter()
                .any(|entry| EqualSid(entry.lgrmi0_sid, sid.0) != 0);
            NetApiBufferFree(buffer.cast());
            found
        }
    }

    pub fn change(on: bool, sid: &str) -> Result<(), String> {
        let sid = Sid::of(sid).ok_or("unknown user")?;
        let group = group_name().ok_or("this Windows doesn't have the group")?;
        let entry = LOCALGROUP_MEMBERS_INFO_0 { lgrmi0_sid: sid.0 };
        let change = if on {
            NetLocalGroupAddMembers
        } else {
            NetLocalGroupDelMembers
        };
        // SAFETY: one entry of level 0, alive during the call.
        let status = unsafe { change(null(), group.as_ptr(), 0, (&raw const entry).cast(), 1) };
        match status {
            0 | ALREADY_MEMBER | NOT_A_MEMBER => Ok(()),
            code => Err(format!("Windows didn't change the group (error {code})")),
        }
    }

    pub fn marked(sid: &str) -> bool {
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(KEY)
            .is_ok_and(|key| key.get_value::<u32, _>(sid).is_ok())
    }

    pub fn mark(sid: &str, on: bool) {
        let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
        if on {
            if let Ok((key, _)) = machine.create_subkey(KEY) {
                let _ = key.set_value(sid, &1u32);
            }
            return;
        }
        if let Ok((key, _)) = machine.create_subkey(KEY) {
            let _ = key.delete_value(sid);
            if key.enum_values().next().is_some() {
                return;
            }
        }
        // Nothing of it stays behind. Keys with something in them do.
        let _ = machine.delete_subkey(KEY);
        let _ = machine.delete_subkey(r"SOFTWARE\WindowsAllInOneUtility");
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn in_token() -> bool {
        false
    }
    pub fn is_member(_sid: &str) -> bool {
        false
    }
    pub fn change(_on: bool, _sid: &str) -> Result<(), String> {
        Err("only on Windows".to_owned())
    }
    pub fn marked(_sid: &str) -> bool {
        false
    }
    pub fn mark(_sid: &str, _on: bool) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_people_are_put_into_the_group() {
        let one = "S-1-5-21-1004336348-1177238915-682003330-1001";
        assert_eq!(parse(&format!("{ARG}on:{one}")), Some((true, one.into())));
        assert_eq!(parse(&format!("{ARG}off:{one}")), Some((false, one.into())));
        for wrong in [
            "on:S-1-5-32-544",
            "on:S-1-1-0",
            "on:",
            "on:S",
            "on:S-1-5-21-1 & calc",
            "on:S-1-5-21-1--2",
            "maybe:S-1-5-21-1-2-3-1001",
        ] {
            assert_eq!(parse(&format!("{ARG}{wrong}")), None, "{wrong}");
        }
        assert_eq!(parse("--autostart"), None);
    }

    /// Only asks; nothing is changed.
    #[cfg(windows)]
    #[test]
    fn windows_answers() {
        let _ = state();
        let command = command(true).expect("a signed-in user");
        assert!(
            command.contains("-SID S-1-5-32-559 -Member S-1-"),
            "{command}"
        );
        assert!(!imp::is_member("S-1-5-21-1-2-3-4"));
    }
}
