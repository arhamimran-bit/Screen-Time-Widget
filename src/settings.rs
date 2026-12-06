//! Widget preferences (position per screen setup, always-on-top, lock) in `data\settings.json`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use crate::util;

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Settings {
    pub x: Option<i32>,
    pub y: Option<i32>,
    #[serde(default)]
    pub topmost: bool,
    #[serde(default)]
    pub locked: bool,
    /// Which view the widget shows: today, last 7 days (default) or last 30 days.
    #[serde(default)]
    pub period: Period,
    /// "Fun limit" from the right-click menu. None = never touched: follow config.json
    /// (on if it has a "limit" block). Some(true/false) = switched on/off from the menu.
    #[serde(default)]
    pub fun_limit: Option<bool>,
    /// Color theme from the right-click menu ("Blue", "Purple"… see theme.rs).
    /// None = "Original": the colors written in config.json.
    #[serde(default)]
    pub theme: Option<String>,
    /// Where you put the widget on each screen setup (screens.rs names them), so it goes back
    /// there when you plug a monitor in or out. `x`/`y` above stay the last spot you dragged it
    /// to (used when a setup has nothing saved yet, and by older versions).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub layouts: BTreeMap<String, Spot>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub x: i32,
    pub y: i32,
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Period {
    Day,
    #[default]
    Week,
    Month,
}

impl Period {
    pub const ALL: [Period; 3] = [Period::Day, Period::Week, Period::Month];

    pub fn label(self) -> &'static str {
        match self {
            Period::Day => "Today",
            Period::Week => "7D",
            Period::Month => "30D",
        }
    }
}

fn path() -> PathBuf {
    util::app_dir().join("settings.json")
}

impl Settings {
    pub fn load() -> Settings {
        fs::read_to_string(path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            util::write_atomic(&path(), &json);
        }
    }
}
