//! dp-codegen: `just gen` writes every gen/ file; `--check` fails if any is stale (CI).

mod emit_catalog;
mod emit_rust;
mod emit_swift;
mod emit_ts;
mod model;

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn outputs(root: &Path) -> Vec<(PathBuf, String)> {
    let api = model::parse(&std::fs::read_to_string(root.join("api/dockplus.api.toml")).unwrap());
    let tokens: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("design/tokens.json")).unwrap())
            .unwrap();
    let ts = root.join("gnome/extension/src/gen");
    let swift = root.join("macos/Shared/gen");
    vec![
        (ts.join("api.ts"), emit_ts::api(&api)),
        (ts.join("tokens.ts"), emit_ts::tokens(&tokens)),
        (ts.join("tokens.css"), emit_ts::css(&tokens)),
        (
            ts.join("catalog.ts"),
            emit_catalog::ts(root) + &emit_catalog::tiles_ts(root),
        ),
        (
            ts.join("org.gnome.shell.extensions.dockplus.tiles.gschema.xml"),
            emit_catalog::tiles_schema(root),
        ),
        (swift.join("Api.swift"), emit_swift::api(&api)),
        (
            root.join("core/dp-client/src/gen/api.rs"),
            emit_rust::api(&api),
        ),
        (swift.join("Tokens.swift"), emit_swift::tokens(&tokens)),
    ]
}

fn main() {
    let check = std::env::args().any(|a| a == "--check");
    let root = root();
    let mut stale = vec![];
    for (path, body) in outputs(&root) {
        let current = std::fs::read_to_string(&path).unwrap_or_default();
        if current == body {
            continue;
        }
        let rel = path.strip_prefix(&root).unwrap().display().to_string();
        if check {
            stale.push(rel);
        } else {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, body).unwrap();
            println!("wrote {rel}");
        }
    }
    if !stale.is_empty() {
        eprintln!(
            "stale generated files (run `just gen`):\n  {}",
            stale.join("\n  ")
        );
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::model::{camel, pascal};

    #[test]
    fn naming() {
        assert_eq!(camel("timer.start"), "timerStart");
        assert_eq!(camel("duration_ms"), "durationMs");
        assert_eq!(pascal("timer.removed"), "TimerRemoved");
    }
}
