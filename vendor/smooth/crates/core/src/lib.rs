//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod applist;
pub mod bluetooth;
pub mod bubble;
pub mod calc;
pub mod codes;
pub mod config;
pub mod counters;
pub mod date;
pub mod desk;
pub mod edit;
pub mod feeds;
pub mod finger;
pub mod flow;
pub mod gpu;
pub mod hush;
pub mod i18n;
pub mod icloud;
pub mod icloud_all;
pub mod ics;
pub mod lattice;
pub mod layout;
pub mod looks;
pub mod lyrics;
pub mod notch;
pub mod placement;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod rich;
pub mod search;
pub mod secrets;
pub mod start;
pub mod stash;
pub mod stats;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod usage;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Smooth";
/// Utility: what it is called where people read it. `APP` stays the name of its folder, its entries and its windows.
pub const NAME: &str = "Desktop Utility";
