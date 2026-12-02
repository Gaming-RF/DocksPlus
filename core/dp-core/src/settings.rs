//! Settings: one TOML file with module switches and global options; both platforms render it.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Error;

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
        }
    }
}

impl Settings {
    /// Missing file = defaults; unknown keys are ignored so older builds can read newer files.
    pub fn load(path: &Path) -> Result<Self, Error> {
        match std::fs::read_to_string(path) {
            Ok(s) => toml::from_str(&s).map_err(|e| Error::Settings(e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(e.into()),
        }
    }

    /// Writes atomically (temp file + rename).
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        let body = toml::to_string_pretty(self).map_err(|e| Error::Settings(e.to_string()))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, body)?;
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
