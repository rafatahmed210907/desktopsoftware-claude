//! Utility: Windows shows a banner of its own for every notification, beside ours. Each program has a switch for that in the
//! settings of Windows ("Show notification banners"), and there is no other way. If somebody wishes so, it is turned off while
//! we show them, and turned on again when we end. Before one is touched, it is written down. Issue 49.
//!
//! What waits for an answer keeps its banner: only that has the buttons. In a package this does nothing: what one writes into
//! the registry only the package sees.
use crate::util::{data_dir, reg_keys, reg_set_u32, reg_u32};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

const SENDERS: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const SWITCH: &str = "ShowBanner";

/// Alarms, programs that ring with a banner, and questions of Windows itself. By parts of their ids, in small letters.
const ANSWERED: [&str; 11] =
    ["microsoft.windowsalarms", "whatsappdesktop", "msteams", "com.squirrel.teams", "microsoft.yourphone", "microsoft.skypeapp", "zoom", "windows.systemtoast", "windows.defender", "sechealthui", "windows.actioncenter"];
fn needed(id: &str) -> bool {
    let id = id.to_lowercase();
    ANSWERED.iter().any(|a| id.contains(a))
}

struct Place<'a> {
    senders: &'a str,
    note: PathBuf,
    /// Those that have ever asked something: the next time must not go unseen either.
    asked: PathBuf,
}
fn place() -> Place<'static> {
    Place { senders: SENDERS, note: data_dir().join("banners-off.txt"), asked: data_dir().join("banners-kept.txt") }
}
fn write(at: &Path, ids: &BTreeSet<String>) -> bool {
    noted(at) == *ids || std::fs::write(at, ids.iter().map(|id| format!("{id}\n")).collect::<String>()).is_ok()
}
fn noted(note: &Path) -> BTreeSet<String> {
    std::fs::read_to_string(note).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(Into::into).collect()
}
impl Place<'_> {
    fn key(&self, id: &str) -> String {
        format!(r"{}\{id}", self.senders)
    }
    fn hide(&self, ids: impl IntoIterator<Item = String>, asks: &BTreeSet<String>) {
        let mut off = noted(&self.note);
        let asks: BTreeSet<String> = noted(&self.asked).into_iter().chain(asks.iter().cloned()).collect();
        write(&self.asked, &asks);
        // One that has asked something since gets its banner back.
        for id in off.iter().filter(|id| asks.contains(*id)).cloned().collect::<Vec<_>>() {
            self.show(&id);
            off.remove(&id);
        }
        // Whoever has turned one off in Windows wants it to stay so.
        let on = |id: &String| !id.is_empty() && !needed(id) && !asks.contains(id) && reg_u32(HKEY_CURRENT_USER, &self.key(id), SWITCH) != Some(0);
        let more: Vec<String> = ids.into_iter().filter(on).collect();
        off.extend(more.iter().cloned());
        // First the note: if that fails nobody could turn them on again.
        if !write(&self.note, &off) {
            return;
        }
        for id in more {
            let _ = reg_set_u32(HKEY_CURRENT_USER, &self.key(&id), SWITCH, 0);
        }
    }
    /// Only if it is as we have left it. Written and not deleted: Windows notices a change at once, and a value that is gone
    /// only later.
    fn show(&self, id: &str) {
        if reg_u32(HKEY_CURRENT_USER, &self.key(id), SWITCH) == Some(0) {
            let _ = reg_set_u32(HKEY_CURRENT_USER, &self.key(id), SWITCH, 1);
        }
    }
    fn give_back(&self) {
        let off = noted(&self.note);
        off.iter().for_each(|id| self.show(id));
        let _ = std::fs::remove_file(&self.note);
    }
    fn all(&self) -> Vec<String> {
        reg_keys(HKEY_CURRENT_USER, self.senders)
    }
}

/// Turn off the banners of everybody who has ever sent something, and of these. `asks`: those that wait for an answer.
fn hide(ids: Vec<String>, asks: BTreeSet<String>) {
    if !crate::package::STORE {
        let p = place();
        p.hide(p.all().into_iter().chain(ids), &asks);
    }
}
/// Whose notifications are there, and which of them wait for an answer. `None`: Windows shows its banners.
pub type Wish = Option<(BTreeSet<String>, BTreeSet<String>)>;
/// One wish after the other, and not on the thread that draws.
pub fn start() -> std::sync::mpsc::Sender<Wish> {
    let (tx, rx) = std::sync::mpsc::channel::<Wish>();
    crate::util::thread("banners", move || {
        for wish in rx {
            match wish {
                Some((ids, asks)) => hide(ids.into_iter().collect(), asks),
                None => give_back(),
            }
        }
    });
    tx
}
/// Turn all of them on again. Safe at any time and from any process.
pub fn give_back() {
    if place().note.exists() {
        place().give_back();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn banners_go_and_come_back_as_they_were() {
        let root = format!(r"Software\SmoothBannerTest{}", std::process::id());
        let p = Place { senders: &root, note: std::env::temp_dir().join(format!("smooth-banners-{}.txt", std::process::id())), asked: std::env::temp_dir().join(format!("smooth-banners-kept-{}.txt", std::process::id())) };
        let banner = |id: &str| reg_u32(HKEY_CURRENT_USER, &p.key(id), SWITCH);
        let set = |id: &str, v| reg_set_u32(HKEY_CURRENT_USER, &p.key(id), SWITCH, v).unwrap();
        for (id, v) in [("Mail", 1), ("Off.By.User", 0), ("Microsoft.WindowsAlarms_8wekyb3d8bbwe!App", 1), ("Chat", 1)] {
            set(id, v);
        }
        p.hide(p.all().into_iter().chain(["New.One".into(), String::new()]), &BTreeSet::new());
        assert_eq!(["Mail", "Off.By.User", "Chat", "New.One"].map(banner), [Some(0); 4]);
        assert_eq!(banner("Microsoft.WindowsAlarms_8wekyb3d8bbwe!App"), Some(1), "only its banner can stop an alarm");
        // Once more, as at the next start: what we have turned off ourselves is not taken for a wish of the user.
        p.hide(p.all(), &BTreeSet::from(["Chat".to_string()]));
        assert_eq!(banner("Chat"), Some(1), "it has asked something");
        p.hide(p.all(), &BTreeSet::new());
        assert_eq!(banner("Chat"), Some(1), "and may do so again");
        // Turned on in the settings of Windows meanwhile.
        set("New.One", 1);
        p.give_back();
        assert_eq!(["Mail", "Off.By.User", "New.One"].map(banner), [Some(1), Some(0), Some(1)]);
        assert!(!p.note.exists());
        let _ = std::fs::remove_file(&p.asked);
        crate::util::reg_delete_tree(HKEY_CURRENT_USER, &root);
    }
}
