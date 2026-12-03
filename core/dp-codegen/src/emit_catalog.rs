//! Catalog output for the GNOME extension: runtime catalog lists (menu bar, clipboard, island, icons, tiles) + the Tiles keybinding schema.

use std::path::Path;

use crate::emit_ts::HEADER;

fn load(root: &Path, rel: &str) -> toml::Value {
    toml::from_str(&std::fs::read_to_string(root.join(rel)).unwrap()).unwrap()
}

fn json(v: &serde_json::Value) -> String {
    serde_json::to_string_pretty(v)
        .unwrap()
        .replace("  ", "    ")
}

pub fn ts(root: &Path) -> String {
    let menubar = load(root, "catalog/menubar.toml");
    let items: Vec<serde_json::Value> = menubar["item"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            serde_json::json!({
                "id": i["id"].as_str().unwrap(),
                "name": i["name"].as_str().unwrap(),
                "default": i.get("default").and_then(|d| d.as_bool()).unwrap_or(false),
            })
        })
        .collect();
    let clip = load(root, "catalog/clipboard.toml");
    let list = |key: &str| -> serde_json::Value {
        clip[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.as_str().unwrap())
            .collect()
    };
    let island = load(root, "catalog/island-tabs.toml");
    let entries = |key: &str, flag: &str| -> serde_json::Value {
        island[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                serde_json::json!({
                    "id": t["id"].as_str().unwrap(),
                    "name": t["name"].as_str().unwrap(),
                    flag: t.get(flag).and_then(|f| f.as_bool()).unwrap_or(false),
                })
            })
            .collect()
    };
    let icons = load(root, "catalog/icons.toml");
    let gnome_icons: serde_json::Map<String, serde_json::Value> = icons["icon"]
        .as_table()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v["gnome"].as_str().unwrap().into()))
        .collect();
    format!(
        "{HEADER}catalog/menubar.toml, catalog/clipboard.toml, catalog/island-tabs.toml, catalog/icons.toml\n\n\
         export interface MenuBarItemDef {{ id: string; name: string; default: boolean }}\n\n\
         export const MENUBAR_ITEMS: readonly MenuBarItemDef[] = {};\n\n\
         /** Paste-back uses Ctrl+Shift+V when the focused app id contains one of these. */\n\
         export const TERMINALS: readonly string[] = {};\n\n\
         /** Copies from these apps (lowercase substring) are never read. */\n\
         export const PASSWORD_MANAGERS: readonly string[] = {};\n\n\
         /** Copies offering one of these types are never read. */\n\
         export const CONCEALED_TYPES: readonly string[] = {};\n\n\
         /** URL query params struck out in link previews (\"x_\" = prefix). */\n\
         export const TRACKING_PARAMS: readonly string[] = {};\n\n\
         /** Island tabs in catalog order; focus = may take the keyboard when a text field is clicked. */\n\
         export const ISLAND_TABS: readonly {{ id: string; name: string; focus: boolean }}[] = {};\n\n\
         /** Island little signs; always = cannot be switched off. */\n\
         export const ISLAND_SIGNS: readonly {{ id: string; name: string; always: boolean }}[] = {};\n\n\
         /** Logical icon name -> Adwaita symbolic icon. */\n\
         export const ICONS: Readonly<Record<string, string>> = {};\n",
        json(&serde_json::json!(items)),
        json(&list("terminals")),
        json(&list("password_managers")),
        json(&list("concealed_types")),
        json(&list("tracking_params")),
        json(&entries("tab", "focus")),
        json(&entries("sign", "always")),
        json(&serde_json::Value::Object(gnome_icons))
    )
}

/// GNOME accelerator for a catalog key ("Left", "U", "=", "Shift+Up", "Super+Left") on Ctrl+Alt; "" = none.
pub fn accel(key: &str) -> Option<String> {
    if key.is_empty() {
        return None;
    }
    let mut parts: Vec<&str> = key.split('+').collect();
    let last = parts.pop()?;
    let name = match last {
        "=" => "equal".to_string(),
        "-" => "minus".to_string(),
        "Space" => "space".to_string(),
        k if k.chars().count() == 1 => k.to_lowercase(),
        k => k.to_string(),
    };
    let mods: String = parts.iter().map(|m| format!("<{m}>")).collect();
    Some(format!("<Control><Alt>{mods}{name}"))
}

/// The 42 actions, then the tools (group "tools").
fn tile_actions(root: &Path) -> Vec<(String, String, String)> {
    let t = load(root, "catalog/tiles-actions.toml");
    let s = |a: &toml::Value, k: &str| {
        a.get(k)
            .and_then(|v| v.as_str())
            .unwrap_or("tools")
            .to_string()
    };
    let tools = t
        .get("tool")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    t["action"]
        .as_array()
        .unwrap()
        .iter()
        .chain(tools.iter())
        .map(|a| (s(a, "id"), s(a, "group"), s(a, "key")))
        .collect()
}

/// TILES_ACTIONS for catalog.ts: id, group and the GSettings key holding its shortcut.
pub fn tiles_ts(root: &Path) -> String {
    let list: Vec<serde_json::Value> = tile_actions(root)
        .into_iter()
        .map(|(id, group, _)| serde_json::json!({ "id": id, "group": group, "setting": format!("tile-{}", id.replace('_', "-")) }))
        .collect();
    format!(
        "\n/** Tiles actions (catalog/tiles-actions.toml); setting = key in the generated tiles schema. */\n\
         export const TILES_ACTIONS: readonly {{ id: string; group: string; setting: string }}[] = {};\n",
        json(&serde_json::json!(list))
    )
}

/// gnome/extension/src/gen/org.gnome.shell.extensions.dockplus.tiles.gschema.xml
pub fn tiles_schema(root: &Path) -> String {
    let mut keys = String::new();
    for (id, _, key) in tile_actions(root) {
        let default = accel(&key).map(|a| format!("'{a}'")).unwrap_or_default();
        keys += &format!(
            "    <key name=\"tile-{}\" type=\"as\">\n      <default><![CDATA[[{default}]]]></default>\n      <summary>{}</summary>\n    </key>\n",
            id.replace('_', "-"),
            id.replace('_', " ")
        );
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!-- GENERATED by core/dp-codegen from catalog/tiles-actions.toml: Tiles shortcuts (GNOME). Do not edit. -->\n\
         <schemalist>\n  <schema id=\"org.gnome.shell.extensions.dockplus.tiles\" path=\"/org/gnome/shell/extensions/dockplus/tiles/\">\n\
         {keys}    <key name=\"saved-system\" type=\"s\">\n      <default>''</default>\n      \
         <summary>GNOME settings Tiles changed, to put back (JSON; kept across crashes)</summary>\n    </key>\n  </schema>\n</schemalist>\n"
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn accelerators() {
        assert_eq!(super::accel("Left").unwrap(), "<Control><Alt>Left");
        assert_eq!(super::accel("U").unwrap(), "<Control><Alt>u");
        assert_eq!(super::accel("=").unwrap(), "<Control><Alt>equal");
        assert_eq!(super::accel("Shift+Up").unwrap(), "<Control><Alt><Shift>Up");
        assert_eq!(
            super::accel("Super+Left").unwrap(),
            "<Control><Alt><Super>Left"
        );
        assert!(super::accel("").is_none());
    }
}
