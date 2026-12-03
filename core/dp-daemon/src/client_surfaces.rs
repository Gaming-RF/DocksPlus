//! Client surfaces: remembers which D-Bus client registered which surfaces, and hides them when the client leaves the bus.
//! A crashed shell or a removed panel applet then stops its provider watches (and ring ownership) on its own.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use dp_core::Core;
use futures_util::StreamExt;
use serde_json::{json, Value};

#[derive(Default, Clone)]
pub struct ClientSurfaces {
    by_client: Arc<Mutex<HashMap<String, BTreeSet<String>>>>,
}

/// The surface a call registers for its sender, if any: provider.watch (on) and surface.visible (true).
pub fn registered_surface(method: &str, args: &str) -> Option<String> {
    let v: Value = serde_json::from_str(args).ok()?;
    let flag = match method {
        "provider.watch" => "on",
        "surface.visible" => "visible",
        _ => return None,
    };
    (v[flag] == true).then(|| v["surface"].as_str().map(str::to_string))?
}

impl ClientSurfaces {
    pub fn note(&self, client: &str, surface: String) {
        self.by_client
            .lock()
            .unwrap()
            .entry(client.to_string())
            .or_default()
            .insert(surface);
    }

    /// Hides every surface the client registered (drops its watches); returns them.
    pub fn client_gone(&self, client: &str, core: &Core) -> Vec<String> {
        let gone: Vec<String> = self
            .by_client
            .lock()
            .unwrap()
            .remove(client)
            .map(|s| s.into_iter().collect())
            .unwrap_or_default();
        for s in &gone {
            let args = json!({ "surface": s, "visible": false }).to_string();
            if let Err(e) = core.call("surface.visible", &args) {
                eprintln!("dockplusd: hide {s}: {e}");
            }
        }
        gone
    }

    /// Follows NameOwnerChanged: a unique name losing its owner = that client left the bus.
    pub async fn follow(self, conn: zbus::Connection, core: Arc<Core>) -> zbus::Result<()> {
        let bus = zbus::fdo::DBusProxy::new(&conn).await?;
        let mut changes = bus.receive_name_owner_changed().await?;
        while let Some(sig) = changes.next().await {
            let Ok(a) = sig.args() else { continue };
            if a.new_owner().is_none() && a.name().starts_with(':') {
                self.client_gone(a.name(), &core);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registering_calls() {
        let w = r#"{"provider":"cpu","surface":"menubar.cpu","on":true}"#;
        assert_eq!(
            registered_surface("provider.watch", w).as_deref(),
            Some("menubar.cpu")
        );
        let off = r#"{"provider":"cpu","surface":"menubar.cpu","on":false}"#;
        assert_eq!(registered_surface("provider.watch", off), None);
        let vis = r#"{"surface":"menubar","visible":true}"#;
        assert_eq!(
            registered_surface("surface.visible", vis).as_deref(),
            Some("menubar")
        );
        assert_eq!(registered_surface("timer.list", "{}"), None);
    }

    #[test]
    fn client_gone_hides_its_surfaces_once() {
        let core = Core::in_memory().unwrap();
        let c = ClientSurfaces::default();
        c.note(":1.42", "menubar.cpu".into());
        c.note(":1.42", "menubar".into());
        assert_eq!(
            c.client_gone(":1.42", &core),
            vec!["menubar", "menubar.cpu"]
        );
        assert!(c.client_gone(":1.42", &core).is_empty());
    }
}
