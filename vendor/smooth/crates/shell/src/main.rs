#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod acts;
mod app;
mod cards;
mod cloud;
mod cloud_all;
mod clips;
mod desk;
mod drop;
mod guard;
mod hall;
#[cfg(test)]
mod hidden;
mod icons;
mod input;
mod install;
mod jobs;
mod layout;
mod lock;
mod notch;
mod notch_picture;
mod notes;
mod overlay;
mod peek;
mod pick;
mod render;
mod search;
mod sheets;
mod state;
mod surface;
mod take;
mod touch;
mod ui;
mod uia;
mod update;
mod verses;
mod views;
mod web;
mod win;

use smooth_platform::{taskbar, util};
use std::time::{Duration, Instant};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::UI::HiDpi::*;

const HELP: &str = "smooth [option]
  (nothing)     start, or open the settings of the running copy
  --try         start beside the Windows taskbar: nothing is hidden, no keys are taken
  --quit        end the running copy; with next: another one follows at once
  --restore     bring the Windows taskbar back
  --reload      let the running copy read its settings again
  --arrange     let the running copy arrange the cards on the desktop
  --folder      make a folder on the desktop with this shortcut in it
  --notch       open or close the motion island, with the keyboard
  --notch-test  show a sample in it: call, music, download or message
  --reads       whether the downloads of this browser can be followed: 0, else 1
  --forget      no longer start with Windows, and disconnect from Claude Code
  --version";

/// How long to wait for Explorer where there is nothing else to do.
const PATIENCE: Duration = Duration::from_secs(2);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map_or("", |s| s.as_str());
    let first = arg(0);
    if matches!(first, "--render" | "--help" | "-h" | "/?" | "--version") {
        // A program without a console can still write to the one it was started from.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    smooth_core::i18n::set_language(util::system_look().language);
    // Utility: a package cannot say so on the command line.
    let first = if first.is_empty() && smooth_platform::package::STORE && smooth_platform::package::started_at_sign_in() { install::SIGN_IN } else { first };
    match first {
        "" | "--try" => run(first == "--try", false),
        // Only if it was on when the computer was turned off.
        install::SIGN_IN if install::turned_off() => {}
        install::SIGN_IN => run(false, true),
        "--render" => {
            if let Err(e) = render::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        "--guard" => guard::detach(arg(1).parse().unwrap_or(0), arg(2) == guard::TRIAL),
        "--watch" => guard::watch(arg(1).parse().unwrap_or(0), arg(2) == guard::TRIAL),
        "--restore" => {
            taskbar::restore();
            smooth_platform::glassed::restore();
            smooth_platform::banners::give_back();
            smooth_platform::deskicons::restore();
        }
        "--quit" => {
            // Utility: `--quit next`: a newer copy takes its place at once.
            if arg(1) == "next" {
                taskbar::next_comes();
            }
            // Come back only when it is gone, so that whatever follows can start a new one.
            if let Some(pid) = win::call(win::Call::Quit) {
                guard::ended(pid, Duration::from_secs(10));
            }
        }
        "--forget" => {
            // Utility: shortcuts in folders of ours go back to the desktop.
            smooth_platform::deskfolders::settle(false, &[]);
            smooth_platform::deskmenu::remove();
            lock::restore_now(Duration::from_secs(5));
            if let Err(e) = install::forget() {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        "--reload" => {
            if win::call(win::Call::Reload).is_none() {
                std::process::exit(1);
            }
        }
        "--arrange" => {
            if win::call(win::Call::Arrange).is_none() {
                std::process::exit(1);
            }
        }
        "--folder" => {
            let Some(note) = smooth_platform::deskfolders::wish(arg(1)) else { std::process::exit(2) };
            if win::call(win::Call::Folder).is_none() {
                let _ = std::fs::remove_file(note);
                std::process::exit(1);
            }
        }
        "--reads" => std::process::exit(i32::from(smooth_platform::webload::Home::of(arg(1)).is_none())),
        "--notch" | "--notch-test" => {
            let call = if first == "--notch" { Some(win::Call::Notch) } else { notch::Try::named(arg(1)).map(win::Call::Try) };
            if call.and_then(win::call).is_none() {
                std::process::exit(1);
            }
        }
        // The running copy asks for this where it may not do it itself.
        "--session" => {
            if let Err(e) = util::session::by_name(arg(1)) {
                std::process::exit(if e.code().is_err() { e.code().0 } else { 1 });
            }
        }
        "--claude-statusline" => install::claude_line(),
        "--version" => println!("{} {}", smooth_core::APP, env!("CARGO_PKG_VERSION")),
        "--help" | "-h" | "/?" => println!("{HELP}"),
        other => {
            eprintln!("unknown option: {other}\n{HELP}");
            std::process::exit(2);
        }
    }
}

fn run(trial: bool, signin: bool) {
    let since = Instant::now();
    while !guard::alone() {
        if signin {
            // The app was faster. Nobody has asked for the settings.
            return;
        }
        // The other copy may be about to end. Then this one takes its place.
        match win::call(win::Call::Show) {
            Some(pid) if !guard::ended(pid, Duration::from_millis(1500)) => return,
            _ if since.elapsed() > Duration::from_secs(5) => return,
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    // Utility: programs started from the bar would work in our folder, leave files of theirs there and hold on to it.
    util::leave_own_folder();
    let var = |k: &str| std::env::var(k).ok();
    let screens = var("SMOOTH_SCREEN").map_or(0, |s| s.split(',').filter_map(|n| n.trim().parse::<u32>().ok()).filter(|n| *n < 32).fold(0, |bits, n| bits | 1 << n));
    let how = app::Run { trial, hands_off: var("SMOOTH_TEST").is_some(), screens };
    if !trial {
        install::note_off(false);
        // A copy that did not end properly may have left the taskbar hidden. Utility: only if this one is not going to hide it as
        // well: it would come into view for nothing.
        let hides = smooth_core::config::Config::load(&util::data_dir().join("config.toml")).general.replace_taskbar;
        if !(hides && taskbar::hidden()) {
            taskbar::give_back(PATIENCE);
        }
        taskbar::next_is_here();
    }
    guard::start(trial);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let text = format!("{} {}\n{p}\n{}\n", smooth_core::APP, env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        let _ = std::fs::write(util::data_dir().join("crash.txt"), text);
        before(p);
    }));
    match std::panic::catch_unwind(|| app::start(how)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            taskbar::give_back(PATIENCE);
            smooth_platform::glassed::restore();
            smooth_platform::banners::give_back();
            smooth_platform::deskicons::restore();
            install::failed(&e);
            std::process::exit(1);
        }
        Err(_) => {
            taskbar::give_back(PATIENCE);
            smooth_platform::glassed::restore();
            smooth_platform::banners::give_back();
            smooth_platform::deskicons::restore();
            std::process::exit(guard::PANIC as i32);
        }
    }
}
