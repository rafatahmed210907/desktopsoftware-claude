//! Utility: an entry in the menu Windows shows for a shortcut: a folder of ours with it. Dropping one shortcut onto another
//! cannot do that: there Windows opens the one with the other. For the current user only, and gone with the widgets.
use crate::util;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

/// Shortcuts to programs, and to addresses such as those of Steam games.
const KINDS: [&str; 2] = ["lnkfile", "InternetShortcut"];
const NAME: &str = "UtilityWidgetsFolder";

fn key(kind: &str) -> String {
    format!(r"Software\Classes\{kind}\shell\{NAME}")
}
/// `says`: in the menu. `exe` is run with `--folder` and the shortcut, once for each that is selected.
pub fn add(says: &str, exe: &str) {
    write(says, exe, &format!("\"{exe}\" --folder \"%1\""));
}
fn write(says: &str, icon: &str, command: &str) {
    for kind in KINDS {
        let k = key(kind);
        let set = |k: &str, name: &str, value: &str| {
            if util::reg_text(HKEY_CURRENT_USER, k, name).as_deref() != Some(value) {
                let _ = util::reg_set_text(HKEY_CURRENT_USER, k, name, value);
            }
        };
        // First of all: a double click must go on opening the program, whatever else there is.
        set(&k, "NeverDefault", "");
        set(&k, "MUIVerb", says);
        set(&k, "Icon", icon);
        set(&k, "MultiSelectModel", "Document");
        set(&format!(r"{k}\command"), "", command);
    }
}
pub fn remove() {
    KINDS.iter().for_each(|kind| util::reg_delete_tree(HKEY_CURRENT_USER, &key(kind)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::{w, Interface, HSTRING, PCSTR, PSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    /// What Windows itself makes of it: all entries for a shortcut by their name, the one of a double click, and ours is run.
    #[test]
    #[ignore = "writes into the menu of Windows for a moment"]
    fn the_entry_is_there_and_a_double_click_still_opens_the_program() {
        let dir = std::env::temp_dir().join(format!("utility menu {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (link, web, said) = (dir.join("A program.lnk"), dir.join("A page.url"), dir.join("said.txt"));
        let (lost, gone) = (dir.join("A lost one.lnk"), dir.join("gone.exe"));
        std::fs::write(&gone, "MZ").unwrap();

        std::fs::write(&web, "[InternetShortcut]\r\nURL=steam://rungameid/1\r\n").unwrap();
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let l: IShellLinkW = windows::Win32::System::Com::CoCreateInstance(&ShellLink, None, windows::Win32::System::Com::CLSCTX_INPROC_SERVER).unwrap();
            l.SetPath(w!(r"C:\Windows\System32\notepad.exe")).unwrap();
            l.cast::<windows::Win32::System::Com::IPersistFile>().unwrap().Save(&HSTRING::from(link.as_os_str()), true).unwrap();
        }
        crate::apps::write_link(&lost, &gone.to_string_lossy(), "", "").unwrap();
        std::fs::remove_file(&gone).unwrap();
        write("Ours", "", &format!("cmd.exe /c echo %1> \"{}\"", said.display()));
        let broken = look(&lost, false);
        eprintln!("broken: {broken:?}");
        for (name, p) in [("whole", &link), ("page", &web), ("broken", &lost)] {
            eprintln!("double click, {name}: {:?} {:?}", ask(p, false, CMF_DEFAULTONLY), ask(p, false, CMF_DEFAULTONLY | CMF_EXPLORE));
        }
        let found: Vec<_> = [&link, &web].into_iter().map(|p| look(p, p == &link)).collect();
        for _ in 0..60 {
            if said.exists() && std::fs::metadata(&said).is_ok_and(|m| m.len() > 0) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let heard = std::fs::read_to_string(&said).unwrap_or_default();
        remove();
        let after = look(&link, false);
        let _ = std::fs::remove_dir_all(&dir);
        eprintln!("{found:?}\n{heard}\n{after:?}");
        for (ours, default) in &found {
            assert!(ours, "it is in the menu");
            assert!(default.eq_ignore_ascii_case("open"), "a double click means {default}");
        }
        assert_eq!(heard.trim(), link.to_string_lossy(), "it gets the shortcut, not what that leads to");
        assert!(!after.0, "and it is gone again");
    }
    /// Is ours in the menu of this file, and what does a double click do? `run`: ours as well.
    fn look(file: &std::path::Path, run: bool) -> (bool, String) {
        ask(file, run, CMF_NORMAL)
    }
    fn ask(file: &std::path::Path, run: bool, how: u32) -> (bool, String) {
        unsafe {
            let mut id: *mut ITEMIDLIST = std::ptr::null_mut();
            SHParseDisplayName(&HSTRING::from(file.as_os_str()), None, &mut id, 0, None).unwrap();
            let mut last = std::ptr::null_mut();
            let parent: IShellFolder = SHBindToParent(id, Some(&mut last)).unwrap();
            let menu: IContextMenu = parent.GetUIObjectOf(HWND::default(), &[last as *const _], None).unwrap();
            let m = CreatePopupMenu().unwrap();
            menu.QueryContextMenu(m, 0, 1, 0x7fff, how).ok().unwrap();
            let verb = |n: u32| {
                let mut b = [0u8; 256];
                let _ = menu.GetCommandString(n as usize - 1, GCS_VERBA, None, PSTR(b.as_mut_ptr()), 256);
                String::from_utf8_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]).into_owned()
            };
            let all: Vec<u32> = (0..GetMenuItemCount(Some(m))).map(|n| GetMenuItemID(m, n)).filter(|n| (1..0x8000).contains(n)).collect();
            let ours = all.iter().copied().find(|n| verb(*n) == NAME);
            let default = GetMenuDefaultItem(m, 0, GMDI_USEDISABLED);
            let default = if (1..0x8000).contains(&default) { verb(default) } else { format!("nothing ({default})") };
            if let Some(n) = ours.filter(|_| run) {
                let i = CMINVOKECOMMANDINFO { cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32, lpVerb: PCSTR((n - 1) as usize as *const u8), nShow: SW_HIDE.0, ..Default::default() };
                menu.InvokeCommand(&i).unwrap();
            }
            let _ = DestroyMenu(m);
            (ours.is_some(), default)
        }
    }
}
