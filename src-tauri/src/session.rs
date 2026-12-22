use anyhow::{Result, anyhow, ensure};
use ruxhop_client::send::Queue;
use ruxhop_core::Engine;
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::{RwLock, oneshot};

pub async fn sign_out(
    slot: Arc<RwLock<Arc<Engine>>>,
    queue: Arc<Queue>,
    local_only: bool,
) -> Result<Value> {
    let engine = slot.try_write_owned().map_err(|_| anyhow!("busy"))?;
    ensure!(!queue.running() && !engine.busy(), "busy");
    let current = engine.clone();
    let (publish, committed) = oneshot::channel();

    // Keep exclusive ownership through rebind. The UI can switch accounts as
    // soon as the local session has been removed from disk. On network errors
    // the callback is dropped, so the original error reaches the confirmation.
    let work = tokio::spawn(async move {
        engine
            .sign_out(local_only, move || {
                let view = queue.clear().map(|()| {
                    queue.forget_tasks();
                    current.view()
                });
                let _ = publish.send(view);
            })
            .await
    });
    match committed.await {
        Ok(view) => view,
        Err(_) => {
            work.await??;
            Err(anyhow!("failed"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{fs, time::Duration};
    use tokio::time::timeout;

    #[tokio::test]
    async fn desktop_publishes_the_local_view_and_propagates_failed_transitions() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().to_owned();
        let stored = json!({"center":{
            "url":"http://127.0.0.1:0","account":"fixture","registration":"test",
            "expires":0,"members":[],"blocked":true
        }});
        fs::write(dir.join("devices.json"), stored.to_string()).unwrap();
        let engine = Engine::open(
            ruxhop_core::new_secret(),
            dir.clone(),
            dir.join("files"),
            false,
        )
        .await
        .unwrap();
        let slot = Arc::new(RwLock::new(engine.clone()));
        let queue = Arc::new(Queue::default());
        let occupied = slot.read().await;
        let error = sign_out(slot.clone(), queue.clone(), true)
            .await
            .unwrap_err();
        assert_eq!(error.to_string(), "busy");
        assert_eq!(engine.view()["center"]["blocked"], true);
        drop(occupied);
        let view = timeout(
            Duration::from_secs(2),
            sign_out(slot.clone(), queue.clone(), true),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(view["center"].is_null());
        assert_eq!(view["revoked"], false);
        drop(slot.read().await);
        let error = timeout(Duration::from_secs(2), sign_out(slot, queue, true))
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(error.to_string(), "invalid");
        engine.close().await;
    }
}
