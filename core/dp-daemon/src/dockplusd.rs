//! dockplusd: owns the dp-core instance on Linux and serves it as org.dockplus.Core1 on the session bus.

use std::path::PathBuf;
use std::sync::Arc;

use dp_core::{Core, API_VERSION};
use zbus::object_server::SignalEmitter;
use zbus::{connection, fdo, interface};

const BUS_NAME: &str = "org.dockplus.Core1";
const PATH: &str = "/org/dockplus/Core1";

struct Core1 {
    core: Arc<Core>,
}

#[interface(name = "org.dockplus.Core1")]
impl Core1 {
    /// Run an API method (api/dockplus.api.toml). Errors are "Code: message".
    async fn call(&self, method: &str, args: &str) -> fdo::Result<String> {
        self.core
            .call(method, args)
            .map_err(|e| fdo::Error::Failed(format!("{}: {e}", e.code())))
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        API_VERSION
    }

    /// Every core event: topic (e.g. "timer.changed") and its JSON payload.
    #[zbus(signal)]
    async fn event(emitter: &SignalEmitter<'_>, topic: &str, payload: &str) -> zbus::Result<()>;
}

fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("DOCKPLUS_DATA_DIR") {
        return PathBuf::from(d);
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    base.join("dockplus")
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db = data_dir().join("core.sqlite");
    let core = Arc::new(Core::open(&db)?);

    // Core events arrive on the scheduler/caller thread; hop them onto tokio to emit signals.
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(String, String)>();
    core.subscribe(move |e| {
        let _ = tx.send((e.topic.clone(), e.payload.to_string()));
    });

    let conn = connection::Builder::session()?
        .name(BUS_NAME)?
        .serve_at(PATH, Core1 { core: core.clone() })?
        .build()
        .await?;
    eprintln!(
        "dockplusd: serving {BUS_NAME} (api v{API_VERSION}), db {}",
        db.display()
    );

    let emitter = SignalEmitter::new(&conn, PATH)?.into_owned();
    let forward = tokio::spawn(async move {
        while let Some((topic, payload)) = rx.recv().await {
            if let Err(e) = Core1::event(&emitter, &topic, &payload).await {
                eprintln!("dockplusd: emit {topic}: {e}");
            }
        }
    });

    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
    forward.abort();
    drop(conn);
    Ok(())
}
