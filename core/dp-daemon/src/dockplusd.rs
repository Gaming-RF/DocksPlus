//! dockplusd: owns the dp-core instance on Linux and serves it as org.dockplus.Core1 on the session bus.

mod art;
mod awake;
mod client_surfaces;
mod jobs;
mod keyring;
mod lyrics;
mod spicy_fetch;

use std::path::PathBuf;
use std::sync::Arc;

use client_surfaces::{registered_surface, ClientSurfaces};
use dp_core::{Core, API_VERSION};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zbus::{connection, fdo, interface};

const BUS_NAME: &str = "org.dockplus.Core1";
const PATH: &str = "/org/dockplus/Core1";

struct Core1 {
    core: Arc<Core>,
    clients: ClientSurfaces,
}

#[interface(name = "org.dockplus.Core1")]
impl Core1 {
    /// Run an API method (api/dockplus.api.toml). Errors are "Code: message".
    async fn call(
        &self,
        method: &str,
        args: &str,
        #[zbus(header)] hdr: Header<'_>,
    ) -> fdo::Result<String> {
        let out = self
            .core
            .call(method, args)
            .map_err(|e| fdo::Error::Failed(format!("{}: {e}", e.code())))?;
        if let (Some(sender), Some(surface)) = (hdr.sender(), registered_surface(method, args)) {
            self.clients.note(sender.as_str(), surface);
        }
        Ok(out)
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
    let (awake_tx, awake_rx) = tokio::sync::mpsc::unbounded_channel::<bool>();
    core.subscribe(move |e| {
        if e.topic == "awake.state" {
            let _ = awake_tx.send(e.payload["on"] == true);
        }
        let _ = tx.send((e.topic.clone(), e.payload.to_string()));
    });
    let (jobs_tx, jobs_rx) = tokio::sync::mpsc::unbounded_channel();
    core.set_job_run(Arc::new(move |j| {
        let _ = jobs_tx.send(j);
    }));
    let (art_tx, art_rx) = tokio::sync::mpsc::unbounded_channel();
    core.set_art_fetch(Arc::new(move |url| {
        let _ = art_tx.send(url);
    }));
    let (lyrics_tx, lyrics_rx) = tokio::sync::mpsc::unbounded_channel();
    let key_tx = lyrics_tx.clone();
    core.set_lyrics_fetch(Arc::new(move |q| {
        let _ = lyrics_tx.send(lyrics::Ask::Track(q));
    }));
    core.set_lyrics_key_keeper(Arc::new(move |k| {
        let _ = key_tx.send(lyrics::Ask::Key(k));
    }));

    let clients = ClientSurfaces::default();
    let conn = connection::Builder::session()?
        .name(BUS_NAME)?
        .serve_at(
            PATH,
            Core1 {
                core: core.clone(),
                clients: clients.clone(),
            },
        )?
        .build()
        .await?;
    let mut follow = tokio::spawn(clients.follow(conn.clone(), core.clone()));
    let conn_media = conn.clone();
    eprintln!(
        "dockplusd: serving {BUS_NAME} (api v{API_VERSION}), db {}",
        db.display()
    );

    let emitter = SignalEmitter::new(&conn, PATH)?.into_owned();
    let mut forward = tokio::spawn(async move {
        while let Some((topic, payload)) = rx.recv().await {
            match Core1::event(&emitter, &topic, &payload).await {
                // The bus is gone (session ended): stop instead of logging every sample forever.
                Err(zbus::Error::InputOutput(e)) => {
                    eprintln!("dockplusd: session bus lost: {e}");
                    return;
                }
                Err(e) => eprintln!("dockplusd: emit {topic}: {e}"),
                Ok(()) => {}
            }
        }
    });

    // Now playing: MPRIS signals -> core; media.control -> the player.
    let (ctl_tx, ctl_rx) = tokio::sync::mpsc::unbounded_channel();
    core.set_media_control(Arc::new(move |player: &str, action: &str, position_ms| {
        let c = dp_media::mpris::Control {
            player: player.to_string(),
            action: action.to_string(),
            position_ms,
        };
        ctl_tx
            .send(c)
            .map_err(|_| "media backend stopped".to_string())
    }));
    let media_core = core.clone();
    let on_change = move |now: Option<dp_media::NowPlaying>| {
        media_core.set_media(now.and_then(|n| serde_json::to_value(n).ok()));
    };
    let media = tokio::spawn(async move {
        if let Err(e) = dp_media::mpris::run(conn_media, on_change, ctl_rx).await {
            eprintln!("dockplusd: media off: {e}");
        }
    });

    // Keep awake (inhibitors live on the session bus) and lyrics lookups.
    let awake = tokio::spawn(awake::run(conn.clone(), awake_rx));
    let lyrics = tokio::spawn(lyrics::run(core.clone(), lyrics_rx));
    let art = tokio::spawn(art::run(core.clone(), art_rx));
    let jobs = tokio::spawn(jobs::run(core.clone(), jobs_rx));

    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
        // Either task ending means the bus connection closed.
        _ = &mut forward => {}
        _ = &mut follow => eprintln!("dockplusd: session bus closed"),
    }
    forward.abort();
    follow.abort();
    media.abort();
    awake.abort();
    lyrics.abort();
    art.abort();
    jobs.abort();
    drop(conn);
    Ok(())
}
