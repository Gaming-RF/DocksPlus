//! Settings: one TOML file with module switches and global options; both platforms render it.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::private_files;
pub use crate::settings_modules::{
    ClipboardSettings, MenuBarSettings, TilesSettings, UnlockSettings, WidgetInstance,
    WidgetOption, WidgetsSettings,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    Glide,
    Jump,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Module id (catalog/modules.toml) -> on/off.
    pub modules: BTreeMap<String, bool>,
    pub motion: Motion,
    pub preset: Option<String>,
    pub menubar: MenuBarSettings,
    pub clipboard: ClipboardSettings,
    pub island: IslandSettings,
    pub dock: DockSettings,
    pub tiles: TilesSettings,
    pub widgets: WidgetsSettings,
    pub unlock: UnlockSettings,
}

/// One dock entry; matches `type.DockItem` in api/dockplus.api.toml.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockItem {
    pub kind: String,
    pub id: String,
}

impl DockItem {
    pub fn new(kind: &str, id: &str) -> Self {
        DockItem {
            kind: kind.into(),
            id: id.into(),
        }
    }
}

/// Look and behaviour; matches `type.DockSettings`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DockPrefs {
    pub position: String,
    pub size: u32,
    pub magnify: f64,
    pub autohide: bool,
    pub animation: String,
    pub indicators: bool,
    pub recents: bool,
    pub recent_count: u32,
    pub overflow: String,
}

impl Default for DockPrefs {
    fn default() -> Self {
        DockPrefs {
            position: "bottom".into(),
            size: 48,
            magnify: 1.5,
            autohide: false,
            animation: "scale".into(),
            indicators: true,
            recents: true,
            recent_count: 3,
            overflow: "pages".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DockSettings {
    pub items: Vec<DockItem>,
    pub prefs: DockPrefs,
    /// False until a shell put the platform's favourite apps in (first run).
    pub apps_seeded: bool,
    pub starter: Option<String>,
}

impl Default for DockSettings {
    fn default() -> Self {
        // Apps come from the shell on first run; then Downloads and the "everyday" starter tiles.
        let mut items = vec![
            DockItem::new("separator", ""),
            DockItem::new("folder", "downloads"),
        ];
        for w in ["clock", "up_next", "now_playing", "timer", "battery"] {
            items.push(DockItem::new("widget", w));
        }
        DockSettings {
            items,
            prefs: DockPrefs::default(),
            apps_seeded: false,
            starter: Some("everyday".into()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IslandSettings {
    /// Shown tabs (catalog/island-tabs.toml ids); kept in catalog order when read.
    pub tabs: Vec<String>,
    /// Last applied set; None after hand changes.
    pub set: Option<String>,
    /// Little signs switched off (everything else is on).
    pub signs_off: Vec<String>,
    /// Fetch now-playing art players give as https URLs (off: no network request for art).
    pub remote_art: bool,
    /// The user gave a Spicy Lyrics key (kept in the system keyring, never here).
    pub spicy_lyrics: bool,
}

impl Default for IslandSettings {
    fn default() -> Self {
        // = the "everyday" set in catalog/island-tabs.toml (a test checks they match).
        let tabs = [
            "home",
            "now_playing",
            "lyrics",
            "timer",
            "battery",
            "up_next",
            "downloads",
            "devices",
        ];
        IslandSettings {
            tabs: tabs.iter().map(|s| s.to_string()).collect(),
            set: Some("everyday".into()),
            signs_off: vec![],
            remote_art: false,
            spicy_lyrics: false,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        let modules = [
            ("menubar", true),
            ("clipboard", false),
            ("island", true),
            ("dock", true),
            ("tiles", false),
            ("widgets", false),
            ("files", false),
            ("unlock", false),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        Settings {
            modules,
            motion: Motion::Glide,
            preset: None,
            menubar: MenuBarSettings::default(),
            clipboard: ClipboardSettings::default(),
            island: IslandSettings::default(),
            dock: DockSettings::default(),
            tiles: TilesSettings::default(),
            widgets: WidgetsSettings::default(),
            unlock: UnlockSettings::default(),
        }
    }
}

impl Settings {
    /// Missing file = defaults; unknown keys are ignored so older builds can read newer files.
    /// A broken file is set aside, its good sections kept (settings_recover.rs).
    pub fn load(path: &Path) -> Result<Self, Error> {
        crate::settings_recover::load(path)
    }

    /// Writes atomically (temp file + rename).
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        let body = toml::to_string_pretty(self).map_err(|e| Error::Settings(e.to_string()))?;
        if let Some(dir) = path.parent() {
            private_files::create_dir(dir)?;
        }
        let tmp = path.with_extension("toml.tmp");
        private_files::write(&tmp, body.as_bytes())?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }

    pub fn module_on(&self, id: &str) -> bool {
        self.modules.get(id).copied().unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_missing_file_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.toml");
        assert_eq!(Settings::load(&p).unwrap(), Settings::default());
        let mut s = Settings::default();
        s.modules.insert("tiles".into(), true);
        s.motion = Motion::Jump;
        s.save(&p).unwrap();
        let back = Settings::load(&p).unwrap();
        assert!(back.module_on("tiles"));
        assert_eq!(back, s);
    }
}
