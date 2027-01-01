//! Utility: how large a file is that a browser is getting. Chromium keeps a small note for each running download, to go on
//! with it after a crash (`shared_proto_db`), and Firefox has `downloads.json`. The entry of one file is looked up by
//! its name, and only the size and the final name are taken from it. The history is not touched.
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Noted {
    pub from: &'static str,
    pub total: Option<u64>,
    /// What the file will be called.
    pub target: Option<String>,
}

/// Utility: where a browser that was added by hand keeps its notes.
#[derive(Clone, Debug, PartialEq)]
pub enum Home {
    Chromium(PathBuf),
    /// The folder with the profiles.
    Firefox(PathBuf),
}
impl Home {
    /// `None`: this program has no notes that can be read, so nobody could say how far it is.
    pub fn of(exe: &str) -> Option<Home> {
        let var = |name| std::env::var_os(name).map(PathBuf::from);
        let (local, roaming) = (var("LOCALAPPDATA")?, var("APPDATA")?);
        let roots: Vec<PathBuf> = ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"].into_iter().filter_map(var).chain([local.join("Programs"), local.clone()]).collect();
        Home::find(Path::new(exe), &roots, &local, &roaming)
    }
    fn find(exe: &Path, roots: &[PathBuf], local: &Path, roaming: &Path) -> Option<Home> {
        let folder = exe.parent()?;
        let mut homes = vec![];
        // `Vivaldi\Application\vivaldi.exe`, for everybody or for one, has `Vivaldi\User Data`.
        if let Some(whole) = folder.ancestors().find(|f| f.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Application"))).and_then(Path::parent) {
            homes.push(whole.join("User Data"));
            homes.extend(roots.iter().filter_map(|r| whole.strip_prefix(r).ok()).filter(|r| r.components().next().is_some()).map(|r| local.join(r).join("User Data")));
        }
        // `Opera GX\opera.exe` has `Opera GX Stable`.
        let names: Vec<&str> = folder.ancestors().take(2).filter_map(|f| f.file_name()?.to_str()).collect();
        homes.extend(names.iter().filter(|n| n.starts_with("Opera")).map(|n| roaming.join("Opera Software").join(format!("{n} Stable"))));
        if let Some(home) = homes.into_iter().find(|h| h.join("Local State").is_file()) {
            return Some(Home::Chromium(home));
        }
        let own = exe.file_stem()?.to_str()?;
        let all = std::iter::once(own).chain(names.first().copied()).map(|n| roaming.join(n).join("Profiles"));
        all.into_iter().find(|p| folders(p).next().is_some()).map(Home::Firefox)
    }
    pub fn find_in(&self, from: &'static str, file: &str) -> Option<Noted> {
        match self {
            Home::Chromium(home) => in_home(home, file).map(|(total, target)| Noted { from, total, target }),
            Home::Firefox(profiles) => folders(profiles).find_map(|p| fox(&read(&p.join("downloads.json"))?, file)).map(|n| Noted { from, ..n }),
        }
    }
}

/// More than this is no such note.
const MOST: u64 = 24 << 20;

/// `file`: the name of the unfinished file, without its folder.
pub fn find(file: &str) -> Option<Noted> {
    let (local, roaming) = (std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?, std::env::var_os("APPDATA").map(PathBuf::from)?);
    if file.ends_with(".part") {
        return folders(&roaming.join(r"Mozilla\Firefox\Profiles")).find_map(|p| fox(&read(&p.join("downloads.json"))?, file));
    }
    let homes = [
        ("Edge", local.join(r"Microsoft\Edge\User Data")),
        ("Chrome", local.join(r"Google\Chrome\User Data")),
        ("Brave", local.join(r"BraveSoftware\Brave-Browser\User Data")),
        ("Opera", roaming.join(r"Opera Software\Opera Stable")),
    ];
    homes.iter().find_map(|(from, home)| in_home(home, file).map(|(total, target)| Noted { from, total, target }))
}
fn folders(of: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(of).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir())
}
fn read(p: &Path) -> Option<Vec<u8>> {
    let small = std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= MOST);
    small.then(|| std::fs::read(p).ok()).flatten()
}
/// Every profile has its own; Opera has it right in its folder, too.
fn in_home(home: &Path, file: &str) -> Option<(Option<u64>, Option<String>)> {
    std::iter::once(home.to_path_buf()).chain(folders(home)).find_map(|p| {
        let logs = std::fs::read_dir(p.join("shared_proto_db")).into_iter().flatten().flatten().map(|e| e.path());
        logs.filter(|l| l.extension().is_some_and(|e| e == "log")).find_map(|l| chromium(&read(&l)?, file))
    })
}

/// A number as Protocol Buffers write it, and where it ends.
fn number(b: &[u8], mut at: usize) -> Option<(u64, usize)> {
    let mut n = 0u64;
    for shift in (0..64).step_by(7) {
        let c = *b.get(at)?;
        at += 1;
        n |= ((c & 0x7F) as u64) << shift;
        if c < 0x80 {
            return Some((n, at));
        }
    }
    None
}
/// The path in a field: how long it is twice over, then the letters.
fn path(field: &[u8]) -> Option<String> {
    let n = u32::from_le_bytes(field.get(4..8)?.try_into().ok()?) as usize;
    let text = field.get(8..8usize.checked_add(n.checked_mul(2)?)?)?;
    Some(String::from_utf16_lossy(&text.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()))
}
const TOTAL: u64 = 10;
const CURRENT: u64 = 13;
const TARGET: u64 = 14;

/// The newest entry whose unfinished file has this name: how large it will be, and its name in the end.
fn chromium(log: &[u8], file: &str) -> Option<(Option<u64>, Option<String>)> {
    let name: Vec<u8> = format!("\\{file}").encode_utf16().flat_map(u16::to_le_bytes).collect();
    let ends = |field: &[u8]| path(field).is_some_and(|p| p.rsplit('\\').next() == Some(file));
    let mut to = log.len();
    while let Some(at) = log.get(..to)?.windows(name.len()).rposition(|w| w == name) {
        // The size is a few fields before the path. Each place that could be it is read from there on.
        for from in (at.saturating_sub(1500)..at).rev().filter(|i| log[*i] == (TOTAL << 3) as u8) {
            let Some((total, mut next)) = number(log, from + 1) else { continue };
            let mut last = TOTAL;
            while let Some((tag, body)) = number(log, next) {
                let (field, kind) = (tag >> 3, tag & 7);
                if field <= last || field > CURRENT || next > at {
                    break;
                }
                last = field;
                next = match kind {
                    0 => number(log, body).map_or(usize::MAX, |n| n.1),
                    2 => {
                        let Some((n, start)) = number(log, body) else { break };
                        let Some(end) = start.checked_add(n as usize).filter(|e| *e <= log.len()) else { break };
                        if field == CURRENT {
                            if !(start < at && at < end && ends(&log[start..end])) {
                                break;
                            }
                            let target = number(log, end).filter(|t| t.0 == TARGET << 3 | 2).and_then(|t| number(log, t.1)).and_then(|(n, s)| path(log.get(s..s.checked_add(n as usize)?)?));
                            let target = target.and_then(|t| t.rsplit('\\').next().map(str::to_string)).filter(|t| !t.is_empty());
                            // Nobody said how much there is: 0, or less than that.
                            return Some((Some(total).filter(|t| *t > 0 && *t < 1 << 50), target));
                        }
                        end
                    }
                    _ => break,
                };
            }
        }
        to = at;
    }
    None
}

fn fox(json: &[u8], file: &str) -> Option<Noted> {
    let all: serde_json::Value = serde_json::from_slice(json).ok()?;
    let ends = |v: &serde_json::Value| v.as_str().is_some_and(|p| p.rsplit('\\').next() == Some(file));
    let d = all.get("list")?.as_array()?.iter().rev().find(|d| ends(&d["target"]["partFilePath"]))?;
    let target = d["target"]["path"].as_str().and_then(|p| p.rsplit('\\').next()).map(str::to_string);
    Some(Noted { from: "Firefox", total: d["totalBytes"].as_u64().filter(|t| *t > 0), target })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(n: u64, data: &[u8]) -> Vec<u8> {
        let mut v = vec![(n << 3 | 2) as u8];
        let mut len = data.len();
        while len > 127 {
            v.push((len & 127) as u8 | 128);
            len >>= 7;
        }
        v.push(len as u8);
        v.extend(data);
        v
    }
    fn text(p: &str) -> Vec<u8> {
        let t: Vec<u8> = p.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let whole = t.len().div_ceil(4) * 4;
        [&(whole as u32 + 4).to_le_bytes()[..], &(p.encode_utf16().count() as u32).to_le_bytes(), &t, &vec![0; whole - t.len()]].concat()
    }
    /// As Edge 143 writes it.
    fn entry(total: &[u8], now: &str, then: &str) -> Vec<u8> {
        [&b"http://127.0.0.1/PPP"[..], &[0x50], total, &field(11, b"application/octet-stream"), &field(12, b"application/zip"), &field(13, &text(now)), &field(14, &text(then)), &[0xC0, 1, 7]].concat()
    }

    #[test]
    fn a_browser_somebody_added_has_its_notes_somewhere() {
        let base = std::env::temp_dir().join(format!("smooth-own-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (local, roaming, programs) = (base.join("Local"), base.join("Roaming"), base.join("Program Files"));
        for home in [local.join(r"Vivaldi\User Data"), local.join(r"Maker\Browser\User Data"), roaming.join(r"Opera Software\Opera GX Stable"), base.join(r"Stick\User Data")] {
            std::fs::create_dir_all(&home).unwrap();
            std::fs::write(home.join("Local State"), "{}").unwrap();
        }
        std::fs::create_dir_all(roaming.join(r"librewolf\Profiles\x.default")).unwrap();
        let roots = [programs.clone(), local.join("Programs"), local.clone()];
        let of = |exe: PathBuf| Home::find(&exe, &roots, &local, &roaming);
        let chromium = |p: PathBuf| Some(Home::Chromium(p));
        assert_eq!(of(local.join(r"Vivaldi\Application\vivaldi.exe")), chromium(local.join(r"Vivaldi\User Data")));
        assert_eq!(of(programs.join(r"Maker\Browser\Application\b.exe")), chromium(local.join(r"Maker\Browser\User Data")));
        assert_eq!(of(base.join(r"Stick\Application\b.exe")), chromium(base.join(r"Stick\User Data")));
        assert_eq!(of(local.join(r"Programs\Opera GX\opera.exe")), chromium(roaming.join(r"Opera Software\Opera GX Stable")));
        assert_eq!(of(programs.join(r"LibreWolf\librewolf.exe")), Some(Home::Firefox(roaming.join(r"librewolf\Profiles"))));
        // Programs that keep no such notes.
        for other in [local.join(r"Discord\app-1.0\Discord.exe"), programs.join(r"7-Zip\7zFM.exe"), programs.join(r"Else\Application\e.exe"), PathBuf::from("x.exe")] {
            assert_eq!(of(other.clone()), None, "{other:?}");
        }
        let _ = std::fs::remove_dir_all(base);
    }
    #[test]
    fn the_size_of_a_running_download_of_chromium() {
        let log = [entry(&[0x80, 0x80, 0x80, 0x0C], r"C:\Users\Ada\Downloads\Unconfirmed 12.crdownload", r"C:\Users\Ada\Downloads\film.mkv"), entry(&[0x90, 3], r"D:\a.zip.crdownload", r"D:\a.zip"), entry(&[0xA0, 3], r"D:\a.zip.crdownload", r"D:\a.zip")].concat();
        assert_eq!(chromium(&log, "Unconfirmed 12.crdownload"), Some((Some(24 << 20), Some("film.mkv".into()))));
        assert_eq!(chromium(&log, "a.zip.crdownload"), Some((Some(416), Some("a.zip".into()))), "the newest one");
        assert_eq!(chromium(&log, "zip.crdownload"), None);
        assert_eq!(chromium(&log, "b.zip.crdownload"), None);
        let unknown = entry(&[0], r"D:\c.zip.crdownload", r"D:\c.zip");
        assert_eq!(chromium(&unknown, "c.zip.crdownload"), Some((None, Some("c.zip".into()))));
        // Cut off anywhere, it is not understood, and nothing worse.
        for n in 0..log.len() {
            let _ = chromium(&log[..n], "a.zip.crdownload");
            let _ = chromium(&log[n..], "a.zip.crdownload");
        }
    }
    #[test]
    fn the_size_of_a_running_download_of_firefox() {
        let json = br#"{"list":[{"source":{"url":"https://example.org/a"},"target":{"path":"C:\\D\\a.iso","partFilePath":"C:\\D\\a.Ab3dE9_x.iso.part"},"totalBytes":5000}]}"#;
        assert_eq!(fox(json, "a.Ab3dE9_x.iso.part"), Some(Noted { from: "Firefox", total: Some(5000), target: Some("a.iso".into()) }));
        assert_eq!(fox(json, "b.iso.part"), None);
        assert_eq!(fox(b"{", "a"), None);
    }
    /// With the profile of a browser that is downloading right now: `SMOOTH_PROFILE`, `SMOOTH_FILE`.
    #[test]
    #[ignore = "needs a browser with a download"]
    fn a_real_one() {
        let (home, file) = (std::env::var("SMOOTH_PROFILE").unwrap(), std::env::var("SMOOTH_FILE").unwrap());
        let t = std::time::Instant::now();
        eprintln!("found: {:?} in {:?}", in_home(Path::new(&home), &file), t.elapsed());
    }
}
