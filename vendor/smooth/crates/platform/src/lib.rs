//! Everything the shell asks of Windows, one module per feature.
//!
//! Slow or blocking calls run on worker threads and report back through a `Post` closure.
//! Nothing here knows about the interface.
pub mod above;
pub mod agents;
pub mod apps;
pub mod audio;
pub mod badges;
pub mod banners;
pub mod batteries;
mod battery_ids;
pub mod browsers;
/// Utility: somebody is calling.
pub mod calls;
pub mod clipboard;
mod counters;
pub mod deskfolders;
pub mod deskgrid;
pub mod deskicons;
pub mod deskmenu;
pub mod displays;
pub mod downloads;
pub mod files;
pub mod glassed;
mod gpu;
pub mod heat;
pub mod load;
mod headset;
pub mod hotspot;
pub mod idle;
pub mod image;
pub mod keyboards;
pub mod keys;
pub mod livewall;
pub mod lockscreen;
pub mod machine;
pub mod makers;
pub mod media;
mod mouse_names;
pub mod net;
/// Utility: the night light of Windows.
pub mod nightlight;
pub mod notify;
pub mod package;
/// Utility: the folders pinned in File Explorer.
pub mod pinned;
pub mod power;
pub mod privacy;
pub mod procs;
pub mod services;
pub mod smallwin;
pub mod sqlite;
pub mod startup;
pub mod stats;
pub mod steam;
pub mod taskbar;
pub mod tasks;
pub mod tray;
pub mod util;
pub mod voice;
pub mod voiceview;
pub mod vpn;
pub mod wallpaper;
pub mod web;
pub mod webload;
pub mod wins;

use std::sync::Arc;

/// How a worker thread reports back.
pub type Post<T> = Arc<dyn Fn(T) + Send + Sync>;

pub use windows::core::{Error, Result};
