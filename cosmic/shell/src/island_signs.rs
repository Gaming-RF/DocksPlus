//! COSMIC Island little signs: connection lost / back (NetworkManager on the system bus) and Do Not Disturb changes
//! (COSMIC's notifications config). Each shows briefly in the pill when its sign is on (island.set_sign).

use std::path::PathBuf;
use std::time::Duration;

use cosmic::app::Task;
use cosmic::iced::futures::{SinkExt, StreamExt};
use cosmic::iced::{stream, Subscription};

use crate::island_app::{Island, Message};
use crate::island_tasks::after;

const SHOW: Duration = Duration::from_millis(1500);
const DND_POLL: Duration = Duration::from_secs(2);
/// NM_STATE_CONNECTED_GLOBAL; below NM_STATE_CONNECTED_LOCAL (50) counts as offline.
const NM_GLOBAL: u32 = 70;
const NM_LOCAL: u32 = 50;

fn dnd_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("cosmic/com.system76.CosmicNotifications/v1/do_not_disturb"))
}

fn dnd() -> Option<bool> {
    std::fs::read_to_string(dnd_path()?)
        .ok()
        .map(|s| s.trim() == "true")
}

/// Do Not Disturb switched on or off (a 2 s look at one small file; no event to listen to).
fn focus() -> Subscription<Message> {
    Subscription::run_with("dp-focus-sign", |_| {
        stream::channel(4, async move |mut out| {
            let mut last = dnd();
            loop {
                tokio::time::sleep(DND_POLL).await;
                let now = dnd();
                if now.is_some() && now != last && last.is_some() {
                    let on = now == Some(true);
                    let label = if on {
                        "Do Not Disturb on"
                    } else {
                        "Do Not Disturb off"
                    };
                    let _ = out
                        .send(Message::Sign(
                            if on { "focus" } else { "focus_off" },
                            label.into(),
                        ))
                        .await;
                }
                last = now;
            }
        })
    })
}

async fn watch_nm(
    out: &mut cosmic::iced::futures::channel::mpsc::Sender<Message>,
) -> zbus::Result<()> {
    let conn = zbus::Connection::system().await?;
    let nm = zbus::Proxy::new(
        &conn,
        "org.freedesktop.NetworkManager",
        "/org/freedesktop/NetworkManager",
        "org.freedesktop.NetworkManager",
    )
    .await?;
    let mut online = nm.get_property::<u32>("State").await? >= NM_LOCAL;
    let mut changes = nm.receive_signal("StateChanged").await?;
    while let Some(msg) = changes.next().await {
        let Ok(state) = msg.body().deserialize::<u32>() else {
            continue;
        };
        if online && state < NM_LOCAL {
            online = false;
            let _ = out
                .send(Message::Sign("offline", "Connection lost".into()))
                .await;
        } else if !online && state >= NM_GLOBAL {
            online = true;
            let _ = out
                .send(Message::Sign("online", "Back online".into()))
                .await;
        }
    }
    Ok(())
}

fn connectivity() -> Subscription<Message> {
    Subscription::run_with("dp-connectivity-sign", |_| {
        stream::channel(4, async move |mut out| loop {
            if let Err(e) = watch_nm(&mut out).await {
                eprintln!("dockplus island: connectivity sign off: {e}");
            }
            // NetworkManager missing or restarted: look again later.
            tokio::time::sleep(Duration::from_secs(60)).await;
        })
    })
}

/// The sign watchers for the signs that are on.
pub fn subscriptions(on: &[String]) -> Vec<Subscription<Message>> {
    let mut v = vec![];
    if on.iter().any(|s| s == "focus") {
        v.push(focus());
    }
    if on.iter().any(|s| s == "connectivity") {
        v.push(connectivity());
    }
    v
}

impl Island {
    pub fn on_sign(&mut self, m: Message) -> Task<Message> {
        match m {
            Message::Sign(icon, label) => {
                self.sign_gen += 1;
                self.sign = Some((icon, label));
                after(SHOW, Message::SignOff(self.sign_gen))
            }
            Message::SignOff(g) if g == self.sign_gen => {
                self.sign = None;
                Task::none()
            }
            _ => Task::none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_switched_on_signs_watch() {
        assert_eq!(subscriptions(&[]).len(), 0);
        assert_eq!(
            subscriptions(&["focus".into(), "caps_lock".into()]).len(),
            1
        );
        assert_eq!(
            subscriptions(&["focus".into(), "connectivity".into()]).len(),
            2
        );
    }
}
