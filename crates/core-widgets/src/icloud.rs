// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! The Apple account whose calendar, reminders and notes the widgets show.
//!
//! A helper beside the app talks to Apple (`vendor/smooth/icloud`, a program
//! of its own). To sign in, the app starts it once more and hands over what
//! the user types, one line of JSON for each step. The password is never
//! written down, neither here nor there. What Apple gives out for it is kept
//! in `%LOCALAPPDATA%\icloud-bridge` until the user signs out.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value as Json, json};

use crate::desktop::{Desktop, wait_until};
use crate::{WidgetError, options};

/// Apple needs some seconds, and somebody has to find their security key.
const ANSWER_TIME: Duration = Duration::from_secs(120);
/// What was changed last still goes to Apple before the helper ends.
const END_TIME: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// The helper comes with this copy of the app.
    pub available: bool,
    /// The email address, once signed in.
    pub account: Option<String>,
    /// The widgets show what is in iCloud.
    pub on: bool,
    /// Apple wants the user to sign in again.
    pub ended: bool,
}

fn error(text: &str) -> WidgetError {
    WidgetError::Icloud(text.to_owned())
}

fn python(helper: &Path) -> PathBuf {
    helper.join(r".venv\Scripts\python.exe")
}

/// Where the helper keeps the session, see `signin.py`.
fn home() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("icloud-bridge"))
}

/// The value of one name in a small JSON file.
fn word(file: &Path, name: &str) -> Option<String> {
    let all: Json = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    Some(all.get(name)?.as_str()?.to_owned())
}

/// Whether the first file was written after the second.
fn newer(file: &Path, than: &Path) -> bool {
    let time = |path: &Path| {
        std::fs::metadata(path)
            .and_then(|data| data.modified())
            .ok()
    };
    time(file) > time(than)
}

/// Nothing to remove is fine.
fn remove(path: &Path) -> bool {
    let done = if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    done.is_ok() || !path.exists()
}

impl Desktop {
    /// The one that came with the app, or else the one somebody has set up.
    fn icloud_helper(&self) -> Option<PathBuf> {
        let shipped = self.program.parent().map(|folder| folder.join("icloud"));
        let built = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .filter(|_| cfg!(debug_assertions))
            .map(|root| root.join(r"vendor\smooth\icloud"));
        let own = options::icloud(&self.settings_file()).ok().flatten();
        [shipped, built, own.map(PathBuf::from)]
            .into_iter()
            .flatten()
            .find(|folder| python(folder).is_file() && folder.join("signin.py").is_file())
    }

    pub fn icloud(&self) -> Result<Account, WidgetError> {
        let on = options::icloud(&self.settings_file())?.is_some();
        let state = self.data.join(r"icloud\state.json");
        let account = home().unwrap_or_default().join("account.json");
        Ok(Account {
            available: self.icloud_helper().is_some(),
            account: word(&account, "account"),
            on,
            // Signing in writes the account; the helper needs a moment to see it.
            ended: on
                && word(&state, "status").as_deref() == Some("signin")
                && newer(&state, &account),
        })
    }

    /// The widgets show what is in iCloud, or no longer.
    pub fn icloud_show(&self, on: bool) -> Result<(), WidgetError> {
        let folder = if on {
            let helper = self.icloud_helper().ok_or_else(no_helper)?;
            Some(helper.to_string_lossy().into_owned())
        } else {
            None
        };
        let file = self.settings_file();
        self.take_over(
            || options::set_icloud(&file, folder.as_deref()),
            || Ok(options::icloud(&file)? == folder),
        )
    }

    pub fn icloud_sign_in(&self) -> Result<SignIn, WidgetError> {
        SignIn::start(&self.icloud_helper().ok_or_else(no_helper)?)
    }

    /// Forgets the session, and what the widgets have kept of the account.
    /// Everything stays in iCloud.
    pub fn icloud_sign_out(&self) -> Result<(), WidgetError> {
        self.icloud_show(false)?;
        // The helper holds a file in there as long as it runs.
        let kept = self.data.join("icloud");
        if !wait_until(END_TIME, || remove(&kept)) {
            return Err(error(
                "iCloud is still saving something. Try again in a moment.",
            ));
        }
        let home = home().ok_or_else(|| error("couldn't find your AppData folder"))?;
        let gone = ["session", "account.json", "check.json"]
            .iter()
            .all(|name| remove(&home.join(name)));
        gone.then_some(())
            .ok_or_else(|| error("The sign-in could not be removed. Try again in a moment."))
    }
}

fn no_helper() -> WidgetError {
    error("This version of the app comes without iCloud.")
}

/// Signing in, from the password to the last step Apple asks for.
pub struct SignIn {
    child: Mutex<Child>,
    talk: Mutex<(ChildStdin, Receiver<String>)>,
}

impl SignIn {
    fn start(helper: &Path) -> Result<Self, WidgetError> {
        let failed = || error("The iCloud helper could not be started.");
        let mut command = Command::new(python(helper));
        command
            .arg(helper.join("signin.py"))
            .arg("--talk")
            .current_dir(helper)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = command.spawn().map_err(|_| failed())?;
        let (Some(to), Some(from)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(failed());
        };
        let (said, answers) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(from).lines().map_while(Result::ok) {
                if said.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child: Mutex::new(child),
            talk: Mutex::new((to, answers)),
        })
    }

    /// What Apple wants next: `code`, `key`, or nothing any more: `done`.
    fn ask(&self, what: &Json) -> Result<String, WidgetError> {
        let mut talk = self.talk.lock().unwrap_or_else(|held| held.into_inner());
        let lost = || error("Signing in was interrupted. Start again.");
        writeln!(talk.0, "{what}")
            .and_then(|()| talk.0.flush())
            .map_err(|_| lost())?;
        let Ok(line) = talk.1.recv_timeout(ANSWER_TIME) else {
            // An answer that comes after all would be taken for the next one.
            self.cancel();
            return Err(lost());
        };
        let answer: Json = serde_json::from_str(&line).map_err(|_| lost())?;
        match (answer["step"].as_str(), answer["error"].as_str()) {
            (Some(step), _) => Ok(step.to_owned()),
            (_, Some(why)) => Err(error(why)),
            _ => Err(lost()),
        }
    }

    pub fn with_password(&self, account: &str, password: &str) -> Result<String, WidgetError> {
        self.ask(&json!({"do": "sign_in", "account": account, "password": password}))
    }

    pub fn with_code(&self, code: &str) -> Result<String, WidgetError> {
        self.ask(&json!({"do": "code", "code": code}))
    }

    pub fn another_code(&self) -> Result<String, WidgetError> {
        self.ask(&json!({"do": "again"}))
    }

    pub fn with_key(&self) -> Result<String, WidgetError> {
        self.ask(&json!({"do": "key"}))
    }

    /// Ends it, also while Apple is asked.
    pub fn cancel(&self) {
        let mut child = self.child.lock().unwrap_or_else(|held| held.into_inner());
        let _ = child.kill();
        let _ = child.wait();
    }
}

impl Drop for SignIn {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_without_the_helper_says_so() {
        let folder = std::env::temp_dir().join(format!("aio-icloud-{}", std::process::id()));
        assert!(!python(&folder).is_file());
        assert!(SignIn::start(&folder).is_err());
        assert!(remove(&folder), "nothing to remove is fine");
        std::fs::create_dir_all(folder.join("session")).unwrap();
        std::fs::write(folder.join("account.json"), r#"{"account": "a@b.c"}"#).unwrap();
        let account = word(&folder.join("account.json"), "account");
        assert_eq!(account.as_deref(), Some("a@b.c"));
        assert!(remove(&folder) && !folder.exists());
    }
}
