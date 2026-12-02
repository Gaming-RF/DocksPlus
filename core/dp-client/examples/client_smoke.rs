//! Smoke test against a live dockplusd: start a 300 ms timer, wait for timer.finished. Run by scripts/client-smoke.sh.

use futures_util::StreamExt;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let c = dp_client::Client::connect().await?;
    let mut events = Box::pin(c.events().await?);
    c.surface_visible("cosmic-applet", true).await?;
    let t = c.timer_start("smoke", 300, "cosmic-applet").await?;
    println!("started {} ({})", t.id, t.state);
    let deadline = tokio::time::sleep(std::time::Duration::from_secs(3));
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            Some(ev) = events.next() => if let dp_client::Event::TimerFinished(f) = ev {
                println!("finished {} ring_owner={:?}", f.id, f.ring_owner);
                assert_eq!(f.ring_owner.as_deref(), Some("cosmic-applet"));
                break;
            },
            _ = &mut deadline => return Err("no timer.finished within 3 s".into()),
        }
    }
    assert!(c.timer_pause("missing").await.is_err());
    println!("CLIENT SMOKE PASS (api v{})", c.core_version().await?);
    Ok(())
}
