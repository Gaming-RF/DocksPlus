//! Settings sections for widgets, tiles, menu bar, clipboard and unlock (re-exported by settings.rs).

use serde::{Deserialize, Serialize};

/// Matches `type.WidgetInstance`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetInstance {
    pub id: String,
    pub widget: String,
    pub size: String,
    pub monitor: u32,
    pub x: i64,
    pub y: i64,
    #[serde(default)]
    pub options: Vec<WidgetOption>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetOption {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetsSettings {
    /// auto | light | dark | clear | tinted
    pub appearance: String,
    pub instances: Vec<WidgetInstance>,
    /// Record which app has focus (local only) for the screen time widgets.
    pub screen_time: bool,
}

impl Default for WidgetsSettings {
    fn default() -> Self {
        WidgetsSettings {
            appearance: "auto".into(),
            instances: vec![],
            screen_time: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TilesSettings {
    /// Edge / corner drags snap windows (the built-in edge tiling is off while Tiles is on).
    pub snap: bool,
    /// Size picker grid (4-12 × 3-8).
    pub grid_cols: u32,
    pub grid_rows: u32,
    /// Todo mode strip: left | right, percent of the width (10-50).
    pub todo_side: String,
    pub todo_percent: u32,
}

impl Default for TilesSettings {
    fn default() -> Self {
        TilesSettings {
            snap: true,
            grid_cols: 6,
            grid_rows: 4,
            todo_side: "right".into(),
            todo_percent: 25,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuBarSettings {
    /// Shown items in order (ids from catalog/menubar.toml).
    pub items: Vec<String>,
}

impl Default for MenuBarSettings {
    fn default() -> Self {
        // catalog/menubar.toml defaults (overview, cpu, memory) + timers, built in phase 1.
        let items = ["overview", "cpu", "memory", "timers"];
        MenuBarSettings {
            items: items.iter().map(|s| s.to_string()).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipboardSettings {
    /// Unpinned items older than this go (0 = keep forever).
    pub keep_days: u32,
    /// At most this many unpinned items (0 = no limit).
    pub max_items: u32,
}

impl Default for ClipboardSettings {
    fn default() -> Self {
        ClipboardSettings {
            keep_days: 30,
            max_items: 1000,
        }
    }
}

/// Face unlock options (on/off is `modules.unlock`; the PAM gate reads both from this file).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UnlockSettings {
    /// relaxed | standard | strict
    pub strictness: String,
}

impl Default for UnlockSettings {
    fn default() -> Self {
        UnlockSettings {
            strictness: "standard".into(),
        }
    }
}
