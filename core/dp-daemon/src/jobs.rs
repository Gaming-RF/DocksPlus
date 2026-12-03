//! Widget jobs: runs what the core asks (git, http, gh, commands) on blocking threads, at most 4 at once.

use std::sync::Arc;

use dp_core::{Core, JobSpec};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::Semaphore;

pub async fn run(core: Arc<Core>, mut rx: UnboundedReceiver<JobSpec>) {
    let slots = Arc::new(Semaphore::new(4));
    while let Some(job) = rx.recv().await {
        let (core, slots) = (core.clone(), slots.clone());
        tokio::spawn(async move {
            let Ok(_slot) = slots.acquire_owned().await else {
                return;
            };
            let now = dp_core::now_ms();
            let (kind, arg) = (job.kind.clone(), job.arg.clone());
            let v = tokio::task::spawn_blocking(move || dp_providers::jobs::run(&kind, &arg, now))
                .await
                .unwrap_or_else(|e| serde_json::json!({ "error": e.to_string() }));
            core.set_job(&job.key, v);
        });
    }
}
