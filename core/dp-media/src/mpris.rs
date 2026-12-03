//! MPRIS (Linux): follows media players over D-Bus signals (no polling), reports the current one, runs controls.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::{FutureExt, StreamExt};
use tokio::sync::mpsc::UnboundedReceiver;
use zbus::message::Type;
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Connection, MatchRule, MessageStream};

use crate::{now_playing, pick, NowPlaying, Raw};

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
/// Players send several signals per change (status, metadata, caps): read once they settle.
const SETTLE: Duration = Duration::from_millis(80);

/// A media.control request for one player.
#[derive(Debug, Clone)]
pub struct Control {
    pub player: String,
    /// play | pause | toggle | next | prev | seek
    pub action: String,
    pub position_ms: Option<u64>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn unwrap<'a>(v: &'a Value<'a>) -> &'a Value<'a> {
    match v {
        Value::Value(inner) => unwrap(inner),
        v => v,
    }
}

fn text(v: Option<&OwnedValue>) -> String {
    match v.map(|v| unwrap(v)) {
        Some(Value::Str(s)) => s.to_string(),
        Some(Value::ObjectPath(p)) => p.to_string(),
        _ => String::new(),
    }
}

fn int(v: Option<&OwnedValue>) -> i64 {
    match v.map(|v| unwrap(v)) {
        Some(Value::I64(n)) => *n,
        Some(Value::U64(n)) => *n as i64,
        Some(Value::I32(n)) => *n as i64,
        Some(Value::U32(n)) => *n as i64,
        Some(Value::F64(n)) => *n as i64,
        _ => 0,
    }
}

fn flag(v: Option<&OwnedValue>) -> bool {
    matches!(v.map(|v| unwrap(v)), Some(Value::Bool(true)))
}

fn texts(v: Option<&OwnedValue>) -> Vec<String> {
    match v.map(|v| unwrap(v)) {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|x| match unwrap(x) {
                Value::Str(s) => Some(s.to_string()),
                _ => None,
            })
            .collect(),
        Some(Value::Str(s)) => vec![s.to_string()],
        _ => vec![],
    }
}

async fn get_all(
    conn: &Connection,
    name: &str,
    iface: &str,
) -> zbus::Result<HashMap<String, OwnedValue>> {
    let reply = conn
        .call_method(
            Some(name),
            PATH,
            Some("org.freedesktop.DBus.Properties"),
            "GetAll",
            &(iface,),
        )
        .await?;
    reply.body().deserialize()
}

async fn read_player(conn: &Connection, name: &str) -> zbus::Result<Raw> {
    let p = get_all(conn, name, PLAYER).await?;
    let root = get_all(conn, name, "org.mpris.MediaPlayer2")
        .await
        .unwrap_or_default();
    let meta: HashMap<String, OwnedValue> = match p.get("Metadata") {
        Some(m) => HashMap::try_from(m.try_clone()?).unwrap_or_default(),
        None => HashMap::new(),
    };
    Ok(Raw {
        name: name.to_string(),
        identity: text(root.get("Identity")),
        status: text(p.get("PlaybackStatus")),
        title: text(meta.get("xesam:title")),
        artists: texts(meta.get("xesam:artist")),
        album: text(meta.get("xesam:album")),
        art_url: text(meta.get("mpris:artUrl")),
        length_us: int(meta.get("mpris:length")),
        position_us: int(p.get("Position")),
        track_id: text(meta.get("mpris:trackid")),
        can_next: flag(p.get("CanGoNext")),
        can_prev: flag(p.get("CanGoPrevious")),
        can_seek: flag(p.get("CanSeek")),
    })
}

async fn players(conn: &Connection) -> zbus::Result<Vec<Raw>> {
    let dbus = zbus::fdo::DBusProxy::new(conn).await?;
    let mut out = vec![];
    for name in dbus.list_names().await? {
        if name.starts_with(PREFIX) {
            // A player that vanishes or hangs mid-read is just skipped.
            if let Ok(Ok(r)) =
                tokio::time::timeout(Duration::from_secs(1), read_player(conn, &name)).await
            {
                out.push(r);
            }
        }
    }
    Ok(out)
}

#[derive(Default)]
struct Tracker {
    last_active: HashMap<String, i64>,
    playing: HashSet<String>,
    track_ids: HashMap<String, String>,
}

impl Tracker {
    async fn current(&mut self, conn: &Connection) -> Option<NowPlaying> {
        let ps = players(conn).await.ok()?;
        let now = now_ms();
        for p in &ps {
            // last_active = when it last started playing; a paused player keeps its time.
            if p.status == "Playing" && self.playing.insert(p.name.clone()) {
                self.last_active.insert(p.name.clone(), now);
            } else if p.status != "Playing" {
                self.playing.remove(&p.name);
            }
            self.track_ids.insert(p.name.clone(), p.track_id.clone());
        }
        let alive = |n: &String| ps.iter().any(|p| &p.name == n);
        self.last_active.retain(|n, _| alive(n));
        self.playing.retain(alive);
        self.track_ids.retain(|n, _| alive(n));
        pick(&ps, |n| self.last_active.get(n).copied().unwrap_or(0)).map(|r| now_playing(r, now))
    }

    async fn control(&self, conn: &Connection, c: &Control) -> zbus::Result<()> {
        let call =
            |m: &'static str| conn.call_method(Some(c.player.as_str()), PATH, Some(PLAYER), m, &());
        match c.action.as_str() {
            "play" => call("Play").await?,
            "pause" => call("Pause").await?,
            "toggle" => call("PlayPause").await?,
            "next" => call("Next").await?,
            "prev" => call("Previous").await?,
            "seek" => {
                let track = self.track_ids.get(&c.player).cloned().unwrap_or_default();
                let path = zbus::zvariant::ObjectPath::try_from(track)?;
                let us = c.position_ms.unwrap_or(0) as i64 * 1000;
                conn.call_method(
                    Some(c.player.as_str()),
                    PATH,
                    Some(PLAYER),
                    "SetPosition",
                    &(path, us),
                )
                .await?
            }
            _ => return Ok(()),
        };
        Ok(())
    }
}

async fn stream(
    conn: &Connection,
    rule: zbus::Result<MatchRule<'static>>,
) -> zbus::Result<MessageStream> {
    MessageStream::for_match_rule(rule?, conn, Some(64)).await
}

/// Runs until the connection or the control channel closes. `on_change` gets every new current-player state.
pub async fn run(
    conn: Connection,
    on_change: impl Fn(Option<NowPlaying>) + Send + 'static,
    mut controls: UnboundedReceiver<Control>,
) -> zbus::Result<()> {
    let sig = || MatchRule::builder().msg_type(Type::Signal);
    let props = sig()
        .interface("org.freedesktop.DBus.Properties")
        .and_then(|b| b.member("PropertiesChanged"))
        .and_then(|b| b.path(PATH))
        .map(|b| b.build());
    let seeked = sig()
        .interface(PLAYER)
        .and_then(|b| b.member("Seeked"))
        .and_then(|b| b.path(PATH))
        .map(|b| b.build());
    let owners = sig()
        .sender("org.freedesktop.DBus")
        .and_then(|b| b.member("NameOwnerChanged"))
        .and_then(|b| b.arg0ns("org.mpris.MediaPlayer2"))
        .map(|b| b.build());
    let mut signals = futures_util::stream::select(
        stream(&conn, props).await?,
        futures_util::stream::select(stream(&conn, seeked).await?, stream(&conn, owners).await?),
    );
    let mut tracker = Tracker::default();
    on_change(tracker.current(&conn).await);
    loop {
        tokio::select! {
            m = signals.next() => {
                if m.is_none() { return Ok(()); }
                tokio::time::sleep(SETTLE).await;
                while let Some(Some(_)) = signals.next().now_or_never() {}
                on_change(tracker.current(&conn).await);
            }
            c = controls.recv() => match c {
                Some(c) => if let Err(e) = tracker.control(&conn, &c).await {
                    eprintln!("dockplusd: media {} on {}: {e}", c.action, c.player);
                },
                None => return Ok(()),
            },
        }
    }
}
