//! COSMIC dock apps: resolve app ids to .desktop entries (name, icon, exec), launch them, read COSMIC's dock favourites.

use std::collections::HashMap;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use cosmic::desktop::{self, fde, DesktopEntryData};

#[derive(Debug, Clone)]
pub struct App {
    pub name: String,
    pub data: DesktopEntryData,
}

/// Looks up app ids (with or without ".desktop") among the installed .desktop files.
pub fn resolve(ids: &[String]) -> HashMap<String, App> {
    let locales = fde::get_languages_from_env();
    let wanted: Vec<String> = ids
        .iter()
        .map(|i| i.trim_end_matches(".desktop").to_string())
        .collect();
    let refs: Vec<&str> = wanted.iter().map(String::as_str).collect();
    let entries = fde::Iter::new(fde::default_paths()).entries(Some(&locales));
    let found: Vec<DesktopEntryData> =
        desktop::load_applications_for_app_ids(entries, &locales, refs, false, true, None)
            .collect();
    let mut out = HashMap::new();
    for (id, short) in ids.iter().zip(&wanted) {
        let hit = found.iter().find(|d| {
            d.id == *short
                || d.id.eq_ignore_ascii_case(short)
                || d.wm_class.as_deref() == Some(short.as_str())
        });
        if let Some(d) = hit {
            out.insert(
                id.clone(),
                App {
                    name: d.name.clone(),
                    data: d.clone(),
                },
            );
        }
    }
    out
}

/// Starts the app detached from us (its own session), so closing the dock never closes it.
pub fn launch(app: &App) -> Result<(), String> {
    let locales = fde::get_languages_from_env();
    let path = app.data.path.clone().ok_or("no .desktop path")?;
    let entry = fde::DesktopEntry::from_path(path, Some(&locales)).map_err(|e| e.to_string())?;
    let argv = entry.parse_exec().map_err(|e| e.to_string())?;
    let (cmd, args) = argv.split_first().ok_or("empty Exec")?;
    let mut c = Command::new(cmd);
    c.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(dir) = &app.data.working_directory {
        c.current_dir(dir);
    }
    c.process_group(0);
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Opens a folder or file with the default app.
pub fn open_path(path: &str) {
    let _ = Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
}

/// COSMIC's own dock favourites (RON list of app ids), for the first run.
pub fn cosmic_favourites() -> Vec<String> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));
    let file = config.join("cosmic/com.system76.CosmicAppList/v1/favorites");
    std::fs::read_to_string(file)
        .map(|s| parse_favourites(&s))
        .unwrap_or_default()
}

/// Pure: the quoted strings of a RON string list.
pub fn parse_favourites(s: &str) -> Vec<String> {
    s.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .filter(|x| !x.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn favourites_list() {
        let s = "[\n    \"Opera GX\",\n    \"com.system76.CosmicFiles\",\n]";
        assert_eq!(
            super::parse_favourites(s),
            ["Opera GX", "com.system76.CosmicFiles"]
        );
    }

    /// Manual check on a real machine: `cargo test -p dp-cosmic-shell -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn resolves_this_machines_favourites() {
        let favs = super::cosmic_favourites();
        let found = super::resolve(&favs);
        for f in &favs {
            println!(
                "{f:30} -> {:?}",
                found.get(f).map(|a| (&a.name, &a.data.path))
            );
        }
    }
}
