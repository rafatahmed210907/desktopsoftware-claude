//! Utility: the keyboards the user has set up in Windows, each a language with a layout, and switching between them.
use crate::util::{reg_keys, reg_text, text};
use windows::core::*;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoEx, LCIDToLocaleName, LOCALE_SISO639LANGNAME2, LOCALE_SLOCALIZEDDISPLAYNAME};
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, HKL};
use windows::Win32::UI::Shell::SHLoadIndirectString;
use windows::Win32::UI::TextServices::*;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, PostMessageW, WM_INPUTLANGCHANGEREQUEST};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keyboard {
    /// Three letters, such as `ENG`.
    pub code: String,
    /// `English (India)`, in the language of Windows.
    pub language: String,
    /// `US`, or the name of an input method.
    pub layout: String,
    lang: u16,
    /// Of a layout; 0 for an input method, such as those for Chinese and Japanese.
    hkl: isize,
    service: u128,
    profile: u128,
}
impl Keyboard {
    pub fn example(code: &str, language: &str, layout: &str) -> Keyboard {
        Keyboard { code: code.into(), language: language.into(), layout: layout.into(), ..Default::default() }
    }
    /// What Windows calls the pair of language and layout.
    fn handle(&self) -> isize {
        if self.hkl != 0 {
            self.hkl
        } else {
            (self.lang as isize) << 16 | self.lang as isize
        }
    }
}

fn about(lang: u16, what: u32) -> String {
    unsafe {
        let (mut name, mut b) = ([0u16; 85], [0u16; 128]);
        if LCIDToLocaleName(lang as u32, Some(&mut name), 0) == 0 || GetLocaleInfoEx(PCWSTR(name.as_ptr()), what, Some(&mut b)) == 0 {
            return String::new();
        }
        text(&b)
    }
}
/// Which layout a handle means: its number, or, with an F in front, the one with that id.
fn number(hkl: isize) -> std::result::Result<String, String> {
    let high = (hkl >> 16) as u16;
    if high & 0xf000 == 0xf000 {
        Err(format!("{:04x}", high & 0xfff))
    } else {
        Ok(format!("{high:08x}"))
    }
}
fn layout(hkl: isize) -> String {
    const ALL: &str = r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts";
    let of = |k: &str, name| reg_text(HKEY_LOCAL_MACHINE, &format!(r"{ALL}\{k}"), name);
    let key = match number(hkl) {
        Ok(k) => k,
        Err(id) => reg_keys(HKEY_LOCAL_MACHINE, ALL).into_iter().find(|k| of(k, "Layout Id").is_some_and(|i| i.eq_ignore_ascii_case(&id))).unwrap_or_default(),
    };
    let own = of(&key, "Layout Display Name").and_then(|n| unsafe {
        let mut b = [0u16; 256];
        SHLoadIndirectString(&HSTRING::from(n), &mut b, None).ok().map(|_| text(&b))
    });
    own.filter(|n| !n.is_empty()).or_else(|| of(&key, "Layout Text")).unwrap_or_default()
}

/// The part of Windows behind this wants a thread of its own kind.
fn apart(name: &str, f: impl FnOnce(ITfInputProcessorProfileMgr) + Send + 'static) {
    let r = std::thread::Builder::new().name(name.into()).spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() {
            if let Ok(m) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER) {
                f(m);
            }
            CoUninitialize();
        }
    });
    if let Err(e) = r {
        eprintln!("cannot start a thread: {e}");
    }
}
fn all(m: &ITfInputProcessorProfileMgr) -> Result<Vec<Keyboard>> {
    unsafe {
        let e = m.EnumProfiles(0)?;
        let mut out: Vec<Keyboard> = vec![];
        loop {
            let (mut p, mut n) = ([TF_INPUTPROCESSORPROFILE::default()], 0);
            // It says "false" at the end, which is no error.
            let _ = e.Next(&mut p, &mut n);
            let [p] = p;
            if n == 0 {
                break;
            }
            let service = p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR;
            if p.dwFlags & TF_IPP_FLAG_ENABLED == 0 || p.dwFlags & TF_IPP_FLAG_SUBSTITUTEDBYINPUTPROCESSOR != 0 || service && p.catid != GUID_TFCAT_TIP_KEYBOARD {
                continue;
            }
            let layout = if service {
                m.cast::<ITfInputProcessorProfiles>().and_then(|x| x.GetLanguageProfileDescription(&p.clsid, p.langid, &p.guidProfile)).map(|s| s.to_string()).unwrap_or_default()
            } else {
                layout(p.hkl.0 as isize)
            };
            let k = Keyboard {
                code: about(p.langid, LOCALE_SISO639LANGNAME2).to_uppercase(),
                language: about(p.langid, LOCALE_SLOCALIZEDDISPLAYNAME),
                layout,
                lang: p.langid,
                hkl: if service { 0 } else { p.hkl.0 as isize },
                service: p.clsid.to_u128(),
                profile: p.guidProfile.to_u128(),
            };
            if !out.contains(&k) {
                out.push(k);
            }
        }
        Ok(out)
    }
}
/// Which of them this handle is. An input method has none of its own, so its language has to do.
fn which(all: &[Keyboard], hkl: isize) -> Option<usize> {
    all.iter().position(|k| k.handle() == hkl).or_else(|| all.iter().position(|k| k.lang == hkl as u16))
}
fn hwnd(w: isize) -> HWND {
    HWND(w as _)
}

/// List them, and say which one `window` types with.
pub fn read(window: isize, post: crate::Post<(Vec<Keyboard>, Option<usize>)>) {
    apart("keyboards", move |m| {
        let all = all(&m).unwrap_or_default();
        let hkl = unsafe { GetKeyboardLayout(GetWindowThreadProcessId(hwnd(window), None)) }.0 as isize;
        let on = which(&all, hkl);
        post((all, on));
    });
}
/// Type with this one from now on. `windows` are asked themselves as well: with a keyboard for each window, which
/// Windows can do, the others keep theirs.
pub fn choose(k: Keyboard, windows: Vec<isize>) {
    apart("keyboard", move |m| unsafe {
        for w in windows.into_iter().filter(|w| *w != 0) {
            let _ = PostMessageW(Some(hwnd(w)), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(k.handle()));
        }
        let kind = if k.hkl == 0 { TF_PROFILETYPE_INPUTPROCESSOR } else { TF_PROFILETYPE_KEYBOARDLAYOUT };
        let _ = m.ActivateProfile(kind, k.lang, &GUID::from_u128(k.service), &GUID::from_u128(k.profile), HKL(k.hkl as _), TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handle_leads_to_its_layout() {
        assert_eq!(number(0x0409_0409), Ok("00000409".into()));
        // Polish typed as English (US), and a layout that shares its language with another one.
        assert_eq!(number(0x0415_0409), Ok("00000415".into()));
        assert_eq!(number(0xf0c0_0409u32 as i32 as isize), Err("00c0".into()));
    }
    #[test]
    fn the_one_in_use_is_found() {
        let k = |lang, hkl| Keyboard { lang, hkl, ..Default::default() };
        let all = [k(0x409, 0x0409_0409), k(0x409, 0x0415_0409), k(0x411, 0)];
        assert_eq!([0x0409_0409, 0x0415_0409, 0x0411_0411, 0x0407_0407].map(|h| which(&all, h)), [Some(0), Some(1), Some(2), None]);
    }
    /// Only reads.
    #[test]
    fn those_of_this_computer_have_names() {
        let (tx, rx) = std::sync::mpsc::channel();
        read(0, std::sync::Arc::new(move |r| drop(tx.send(r))));
        // A computer without a desktop, such as one that only runs tests, may have none.
        for k in rx.recv_timeout(std::time::Duration::from_secs(20)).map(|r| r.0).unwrap_or_default() {
            println!("{k:?}");
            assert!(!k.layout.is_empty() || !k.language.is_empty());
        }
    }
}
