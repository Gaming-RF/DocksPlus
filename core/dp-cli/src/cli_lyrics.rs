//! dockplus lyrics: shows where lyrics come from and reads the user's own Spicy Lyrics key.

use std::io::IsTerminal;

use serde_json::{json, Value};

pub const HELP: &str =
    "dockplus lyrics [key|forget-key]   (key: your Spicy Lyrics secret key, read from stdin)";

pub fn run(
    args: &[&str],
    call: impl Fn(&str, Value) -> Result<Value, String>,
) -> Result<(), String> {
    let source = match args {
        [] => call("lyrics.source", json!({}))?,
        ["key"] => {
            let mut s = call("lyrics.set_key", json!({ "key": read_key()? }))?;
            while s["saving"] == true {
                std::thread::sleep(std::time::Duration::from_millis(200));
                s = call("lyrics.source", json!({}))?;
            }
            s
        }
        ["forget-key"] => call("lyrics.set_key", json!({ "key": "" }))?,
        _ => return Err(HELP.into()),
    };
    print_source(&source);
    Ok(())
}

/// From stdin only: an argument would stay in the shell history and show in `ps`.
fn read_key() -> Result<String, String> {
    if std::io::stdin().is_terminal() {
        println!("Paste your Spicy Lyrics secret key (it shows on screen) and press Enter:");
    }
    let mut key = String::new();
    std::io::stdin()
        .read_line(&mut key)
        .map_err(|e| e.to_string())?;
    match key.trim() {
        "" => Err("no key given".into()),
        k => Ok(k.to_string()),
    }
}

fn print_source(s: &Value) {
    match s["spicy_lyrics"] == true {
        true => println!("Spicy Lyrics (your key), then LRCLIB"),
        false => println!("LRCLIB"),
    }
    let why = match s["problem"].as_str() {
        None => return,
        Some("no_keyring") => {
            "the system keyring did not answer, so the key could not be kept or read"
        }
        Some("locked") => "the system keyring is locked",
        Some("missing") => "the key is no longer in the system keyring",
        Some("refused") => "Spicy Lyrics refused the key",
        Some(other) => other,
    };
    println!("problem: {why}");
}
