//! Settings recovery: a settings.toml that does not parse is set aside and its good sections kept, so DockPlus still starts.

use std::path::{Path, PathBuf};

use crate::clock::now_ms;
use crate::error::Error;
use crate::private_files;
use crate::settings::Settings;

/// Behind `Settings::load`. A broken file is copied to settings.bad-<time>.toml and replaced by what could be kept.
/// Still fails when the file cannot be read or copied: starting anyway would later overwrite the user's settings.
pub(crate) fn load(path: &Path) -> Result<Settings, Error> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
        Err(e) => return Err(e.into()),
    };
    let text = String::from_utf8_lossy(&bytes);
    let why = match (toml::from_str::<Settings>(&text), &text) {
        (Ok(s), std::borrow::Cow::Borrowed(_)) => return Ok(s),
        (Ok(_), _) => "not valid UTF-8".to_string(),
        (Err(e), _) => e.to_string(),
    };
    let copy = set_aside(path, &bytes)?;
    let (settings, lost) = salvage(&text);
    settings.save(path)?;
    eprintln!(
        "dockplus: {} is broken, {}; the old file is {}\n{why}",
        path.display(),
        match lost {
            Some(l) => format!("back to defaults: {}", l.join(", ")),
            None => "back to defaults for everything".into(),
        },
        copy.display(),
    );
    Ok(settings)
}

fn set_aside(path: &Path, bytes: &[u8]) -> Result<PathBuf, Error> {
    let copy = path.with_extension(format!("bad-{}.toml", now_ms()));
    private_files::write(&copy, bytes)?;
    Ok(copy)
}

/// Every top-level entry that is valid on its own, and the names of the others. None = not TOML at all.
fn salvage(text: &str) -> (Settings, Option<Vec<String>>) {
    let Ok(all) = text.parse::<toml::Table>() else {
        return (Settings::default(), None);
    };
    let (mut good, mut lost) = (toml::Table::new(), vec![]);
    for (key, value) in all {
        let alone = toml::Table::from_iter([(key.clone(), value.clone())]);
        if alone.try_into::<Settings>().is_ok() {
            good.insert(key, value);
        } else {
            lost.push(key);
        }
    }
    (good.try_into().unwrap_or_default(), Some(lost))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bad_copies(dir: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.to_string_lossy().contains(".bad-"))
            .collect()
    }

    #[test]
    fn a_bad_value_loses_only_its_section() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.toml");
        let text = "motion = \"sideways\"\n[modules]\ntiles = true\n[island]\nremote_art = \"maybe\"\n[dock.prefs]\nsize = 64\n";
        std::fs::write(&p, text).unwrap();
        let s = load(&p).unwrap();
        assert!(s.module_on("tiles"));
        assert_eq!(s.dock.prefs.size, 64);
        assert_eq!(s.motion, Settings::default().motion);
        assert_eq!(s.island, Settings::default().island);
        let copies = bad_copies(d.path());
        assert_eq!(copies.len(), 1);
        assert_eq!(std::fs::read_to_string(&copies[0]).unwrap(), text);
        // The replacement is good: the next start changes nothing.
        assert_eq!(load(&p).unwrap(), s);
        assert_eq!(bad_copies(d.path()).len(), 1);
    }

    #[test]
    fn not_toml_or_not_text_starts_with_defaults() {
        for bytes in [
            &b"modules = [oops\n"[..],
            &b"motion = \"glide\" # \xff\n"[..],
        ] {
            let d = tempfile::tempdir().unwrap();
            let p = d.path().join("settings.toml");
            std::fs::write(&p, bytes).unwrap();
            assert_eq!(load(&p).unwrap(), Settings::default());
            assert_eq!(std::fs::read(&bad_copies(d.path())[0]).unwrap(), bytes);
        }
    }

    #[test]
    fn good_and_missing_files_are_left_alone() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.toml");
        assert_eq!(load(&p).unwrap(), Settings::default());
        assert!(!p.exists());
        std::fs::write(&p, "motion = \"jump\"\nfuture = 1\n").unwrap();
        load(&p).unwrap();
        assert!(bad_copies(d.path()).is_empty());
        assert!(std::fs::read_to_string(&p).unwrap().contains("future"));
    }
}
