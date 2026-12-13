// Exercises the real HKCU Run toggle with a uniquely-named test value.
#![cfg(windows)]

use core_system::StartupManager;

const NAME: &str = "WindowsAllInOneUtilitySelfTest";

#[test]
fn disable_and_reenable_round_trip() {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run = match hkcu.open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        KEY_READ | KEY_WRITE,
    ) {
        Ok(key) => key,
        // Some managed machines deny writes to Run; nothing to exercise there.
        Err(_) => return,
    };
    if run
        .set_value(NAME, &"C:\\nonexistent\\self-test.exe")
        .is_err()
    {
        return;
    }

    let manager = StartupManager::new();
    let id = format!("hkcu-run:{NAME}");
    assert!(
        manager
            .list()
            .unwrap()
            .iter()
            .any(|e| e.id == id && e.enabled)
    );

    manager.set_enabled(&id, false).unwrap();
    assert!(
        manager
            .list()
            .unwrap()
            .iter()
            .any(|e| e.id == id && !e.enabled)
    );

    manager.set_enabled(&id, true).unwrap();
    assert!(
        manager
            .list()
            .unwrap()
            .iter()
            .any(|e| e.id == id && e.enabled)
    );

    run.delete_value(NAME).unwrap();
}
