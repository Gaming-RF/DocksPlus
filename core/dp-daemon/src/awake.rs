//! Keep awake: holds an idle + suspend inhibitor while awake.state is on (freedesktop ScreenSaver, else GNOME session).

use tokio::sync::mpsc::UnboundedReceiver;
use zbus::Connection;

const REASON: &str = "Keep Awake is on in DockPlus";
const APP: &str = "DockPlus";

enum Held {
    /// org.freedesktop.ScreenSaver cookie (COSMIC, KDE, many others).
    ScreenSaver(u32),
    /// org.gnome.SessionManager cookie (GNOME: idle + suspend).
    Gnome(u32),
}

async fn inhibit(conn: &Connection) -> zbus::Result<Held> {
    let gnome = conn
        .call_method(
            Some("org.gnome.SessionManager"),
            "/org/gnome/SessionManager",
            Some("org.gnome.SessionManager"),
            "Inhibit",
            &(APP, 0u32, REASON, 4u32 | 8u32),
        )
        .await;
    if let Ok(m) = gnome {
        return Ok(Held::Gnome(m.body().deserialize()?));
    }
    let m = conn
        .call_method(
            Some("org.freedesktop.ScreenSaver"),
            "/org/freedesktop/ScreenSaver",
            Some("org.freedesktop.ScreenSaver"),
            "Inhibit",
            &(APP, REASON),
        )
        .await?;
    Ok(Held::ScreenSaver(m.body().deserialize()?))
}

async fn release(conn: &Connection, held: Held) -> zbus::Result<()> {
    match held {
        Held::Gnome(c) => conn
            .call_method(
                Some("org.gnome.SessionManager"),
                "/org/gnome/SessionManager",
                Some("org.gnome.SessionManager"),
                "Uninhibit",
                &(c,),
            )
            .await
            .map(|_| ()),
        Held::ScreenSaver(c) => conn
            .call_method(
                Some("org.freedesktop.ScreenSaver"),
                "/org/freedesktop/ScreenSaver",
                Some("org.freedesktop.ScreenSaver"),
                "UnInhibit",
                &(c,),
            )
            .await
            .map(|_| ()),
    }
}

/// Follows awake.state (true = on). Both services drop the inhibitor by themselves if we exit.
pub async fn run(conn: Connection, mut states: UnboundedReceiver<bool>) {
    let mut held: Option<Held> = None;
    while let Some(on) = states.recv().await {
        match (on, held.take()) {
            (true, None) => match inhibit(&conn).await {
                Ok(h) => held = Some(h),
                Err(e) => eprintln!("dockplusd: keep awake: no inhibitor service: {e}"),
            },
            (false, Some(h)) => {
                if let Err(e) = release(&conn, h).await {
                    eprintln!("dockplusd: keep awake: release: {e}");
                }
            }
            (_, h) => held = h,
        }
    }
}
