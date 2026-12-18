use super::*;
use tokio::time::{Duration, sleep};

// A signed long poll carries only an invalidation. Never trust a watch response
// to add a member, extend a lease or revoke an identity.
const PATH: &str = "/v1/device/watch";

impl Engine {
    async fn watch_once(&self, directory: &directory::Directory, announce: bool) -> Result<bool> {
        let body = json!({
            "nonce":state::token(), "time":now(), "registration":directory.registration,
            "cursor":directory.presence, "announce":announce
        })
        .to_string();
        let proof = self
            .ep()
            .secret_key()
            .sign(ruxhop_wire::center_message(PATH, &body).as_bytes());
        let packet = json!({"id":self.id(),"body":body,"signature":hex::encode(proof.to_bytes())});
        let url = format!("{}{PATH}", center::origin(&directory.url)?);
        let reply = center::post(self.center_client().await?, &url, &packet).await?;
        if reply["code"] == 403 {
            return Ok(true);
        }
        reply["data"]["changed"].as_bool().context("invalid")
    }

    pub(crate) fn watch_directory(self: &Arc<Self>) {
        let app = self.clone();
        let mut updates = app.directory_updates.subscribe();
        let mut resumes = app.rediscover.subscribe();
        tokio::spawn(async move {
            let mut current = None;
            let mut delay = 1;
            loop {
                updates.borrow_and_update();
                let epoch = *resumes.borrow_and_update();
                let previous = app.lock().disk.center.clone();
                let Some(directory) = previous.filter(|d| d.valid() && d.presence.is_some()) else {
                    current = None;
                    tokio::select! {
                        _=app.closed()=>break,
                        _=updates.changed()=>continue,
                        _=resumes.changed()=>continue,
                    }
                };
                let identity = (directory.url.clone(), directory.registration.clone(), epoch);
                let announce = current.as_ref() != Some(&identity);
                let result = tokio::select! {
                    _=app.closed()=>break,
                    _=resumes.changed()=>continue,
                    _=updates.changed()=>continue,
                    result=app.watch_once(&directory,announce)=>result,
                };
                let wait = match result {
                    Ok(changed) => {
                        current = Some(identity);
                        delay = 1;
                        if !changed {
                            continue;
                        }
                        app.directory_wake.notify_one();
                        2
                    }
                    Err(_) => {
                        let wait = delay;
                        delay = (delay * 2).min(15);
                        wait
                    }
                };
                tokio::select! {
                    _=app.closed()=>break,
                    _=updates.changed()=>{},
                    _=resumes.changed()=>{},
                    _=sleep(Duration::from_secs(wait))=>{},
                }
            }
        });
    }
}
