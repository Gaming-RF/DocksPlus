//! Keyring: the user's Spicy Lyrics key in the Secret Service (GNOME Keyring, KWallet). Never in a file or a log.

use std::collections::HashMap;

use secret_service::{EncryptionType, Error, SecretService};

/// Kept codes: the core sends them on as `type.LyricsSource` problem.
pub const NO_KEYRING: &str = "no_keyring";
pub const LOCKED: &str = "locked";

fn attributes() -> HashMap<&'static str, &'static str> {
    HashMap::from([
        ("application", "org.dockplus"),
        ("service", "api.spicylyrics.org"),
    ])
}

fn code(e: Error) -> &'static str {
    eprintln!("dockplusd: keyring: {e}");
    match e {
        Error::Locked | Error::Prompt => LOCKED,
        _ => NO_KEYRING,
    }
}

/// Stores the key, replacing an older one. May show the keyring's own password prompt: the user just asked for this.
pub async fn save(key: &str) -> Result<(), &'static str> {
    let go = async {
        let ss = SecretService::connect(EncryptionType::Dh).await?;
        let c = match ss.get_default_collection().await {
            // A new account or auto-login: no keyring made yet. The system asks for its password.
            Err(Error::NoResult) => ss.create_collection("Login", "default").await?,
            c => c?,
        };
        c.unlock().await?;
        c.create_item(
            "DockPlus: Spicy Lyrics key",
            attributes(),
            key.as_bytes(),
            true,
            "text/plain",
        )
        .await
        .map(|_| ())
    };
    go.await.map_err(code)
}

/// The kept key; None = there is none. Never prompts: this runs because a song started, not because the user asked.
pub async fn load() -> Result<Option<String>, &'static str> {
    let go = async {
        let ss = SecretService::connect(EncryptionType::Dh).await?;
        let found = ss.search_items(attributes()).await?;
        match (found.unlocked.first(), found.locked.is_empty()) {
            (Some(item), _) => Ok(String::from_utf8(item.get_secret().await?).ok()),
            (None, true) => Ok(None),
            (None, false) => Err(Error::Locked),
        }
    };
    go.await.map_err(code)
}

pub async fn forget() -> Result<(), &'static str> {
    let go = async {
        let ss = SecretService::connect(EncryptionType::Dh).await?;
        let found = ss.search_items(attributes()).await?;
        for item in found.unlocked.iter().chain(&found.locked) {
            item.unlock().await?;
            item.delete().await?;
        }
        Ok(())
    };
    go.await.map_err(code)
}
