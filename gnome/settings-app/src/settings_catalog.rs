//! Catalog lists the settings pages loop over (modules, menu bar items, island tabs / sets / signs) + which shell runs.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Module {
    pub id: String,
    pub name: String,
    pub does: String,
}

/// A menu bar item, island tab or little sign. `shells` = Linux desktops that draw it.
#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub does: String,
    #[serde(default)]
    pub bar: String,
    #[serde(default)]
    pub sets: Vec<String>,
    #[serde(default)]
    pub shells: Vec<String>,
    #[serde(default)]
    pub always: bool,
}

#[derive(Deserialize)]
struct Modules {
    module: Vec<Module>,
}
#[derive(Deserialize)]
struct Menubar {
    item: Vec<Entry>,
}
#[derive(Deserialize)]
struct Island {
    tab: Vec<Entry>,
    sign: Vec<Entry>,
}

pub fn modules() -> Vec<Module> {
    toml::from_str::<Modules>(include_str!("../../../catalog/modules.toml"))
        .expect("modules.toml")
        .module
}

pub fn menubar_items() -> Vec<Entry> {
    toml::from_str::<Menubar>(include_str!("../../../catalog/menubar.toml"))
        .expect("menubar.toml")
        .item
}

fn island() -> Island {
    toml::from_str(include_str!("../../../catalog/island-tabs.toml")).expect("island-tabs.toml")
}

pub fn island_tabs() -> Vec<Entry> {
    island().tab
}

pub fn island_signs() -> Vec<Entry> {
    island().sign
}

/// Island sets in the order the catalog first names them.
pub fn island_sets() -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for t in island_tabs() {
        for s in t.sets {
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out
}

/// "gnome", "cosmic" or "" (another desktop: show everything the core knows).
pub fn shell() -> &'static str {
    let d = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_lowercase();
    if d.contains("cosmic") {
        "cosmic"
    } else if d.contains("gnome") || d.contains("ubuntu") || d.contains("unity") {
        "gnome"
    } else {
        ""
    }
}

/// Drawn on this desktop (or no desktop known).
pub fn here(e: &Entry) -> bool {
    shell().is_empty() || e.shells.iter().any(|s| s == shell())
}

/// "everyday" -> "Everyday".
pub fn title_case(id: &str) -> String {
    id.split('_')
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `shells = ["gnome"]` must match what the GNOME extension really builds, or Settings offers dead switches.
    #[test]
    fn gnome_marks_match_the_extension() {
        let ext = "../extension/src/modules";
        let menubar = std::fs::read_to_string(format!("{ext}/menubar/menubar.ts")).unwrap();
        let panel = std::fs::read_to_string(format!("{ext}/island/island-panel.ts")).unwrap();
        let built = |src: &str, block: &str, id: &str| {
            let start = src.find(block).expect(block);
            let end = start + src[start..].find("};").unwrap();
            src[start..end].contains(&format!("    {id}:"))
        };
        for e in menubar_items() {
            let gnome = e.shells.iter().any(|s| s == "gnome");
            assert_eq!(
                gnome,
                built(&menubar, "const BUILDERS", &e.id),
                "menubar {}",
                e.id
            );
        }
        for e in island_tabs() {
            let gnome = e.shells.iter().any(|s| s == "gnome");
            assert_eq!(
                gnome,
                built(&panel, "const BUILT", &e.id),
                "island tab {}",
                e.id
            );
        }
        assert_eq!(modules().len(), 8);
        assert_eq!(island_sets()[0], "everyday");
        assert_eq!(title_case("now_playing"), "Now Playing");
    }
}
