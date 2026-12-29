//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod battery;
pub mod bluetooth;
pub mod bubble;
pub mod calc;
pub mod codes;
pub mod config;
pub mod convert;
pub mod date;
pub mod download;
pub mod edit;
pub mod feeds;
pub mod flow;
pub mod habits;
pub mod hush;
pub mod i18n;
pub mod ics;
pub mod island;
pub mod keyboard;
pub mod layout;
pub mod live;
pub mod looks;
pub mod lyrics;
pub mod mouse;
pub mod night;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod stash;
pub mod steam;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod usage;
pub mod wallpaper_engine;
pub mod widgets;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Smooth";
