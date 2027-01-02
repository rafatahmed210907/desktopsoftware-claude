//! Utility: the folders that are pinned in File Explorer ("Quick access"), for the menu of its button on the bar: issue 86.
use crate::util::take;
use crate::Post;
use windows::core::*;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::UI::Shell::PropertiesSystem::PSGetPropertyKeyFromName;
use windows::Win32::UI::Shell::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub name: String,
    /// What `util::open` opens.
    pub path: String,
}
/// As many as Windows shows there.
const MOST: usize = 12;

/// What opens a place by the name the shell gives it: a path, or a number for places without one, such as "This PC".
fn target(name: &str) -> String {
    if name.starts_with("::") { format!("shell:{name}") } else { name.into() }
}
/// In their order. Takes a moment, longer with folders on the network.
pub fn folders() -> Vec<Folder> {
    read().unwrap_or_default()
}
fn read() -> Result<Vec<Folder>> {
    unsafe {
        let mut key = PROPERTYKEY::default();
        PSGetPropertyKeyFromName(w!("System.Home.IsPinned"), &mut key)?;
        let home: IShellItem = SHCreateItemFromParsingName(w!("shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}"), None)?;
        let list: IEnumShellItems = home.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = vec![];
        while out.len() < MOST {
            let (mut one, mut n) = ([None], 0);
            if list.Next(&mut one, Some(&mut n)).is_err() || n == 0 {
                break;
            }
            let Some(i) = one[0].take() else { break };
            // The ones often used are there, too.
            if !i.cast::<IShellItem2>()?.GetBool(&key).is_ok_and(|b| b.as_bool()) {
                continue;
            }
            let (Ok(name), Ok(path)) = (i.GetDisplayName(SIGDN_NORMALDISPLAY), i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)) else { continue };
            out.push(Folder { name: take(name), path: target(&take(path)) });
        }
        Ok(out)
    }
}
/// Read them on a thread of its own.
pub fn look(post: Post<Vec<Folder>>) {
    crate::util::thread("pinned folders", move || post(folders()));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places_without_a_path_open_as_well() {
        assert_eq!(target(r"C:\Users\Ada\Downloads"), r"C:\Users\Ada\Downloads");
        assert_eq!(target("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"), "shell:::{20D04FE0-3AEA-1069-A2D8-08002B30309D}");
    }
    /// Only looks.
    #[test]
    fn those_of_this_computer_can_be_read() {
        let (tx, rx) = std::sync::mpsc::channel();
        look(std::sync::Arc::new(move |v| drop(tx.send(v))));
        let all = rx.recv_timeout(std::time::Duration::from_secs(20)).unwrap();
        println!("{} pinned folders", all.len());
        assert!(all.len() <= MOST && all.iter().all(|f| !f.name.is_empty() && !f.path.is_empty()));
    }
}
