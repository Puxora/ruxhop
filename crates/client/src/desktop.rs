//! Local desktop automation. Only the GUI can update the access policy.
use crate::{
    control::{self, Call},
    send::Queue,
};
use anyhow::{Context, Result, bail, ensure};
use ruxhop_core::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, RwLock},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::{RwLock as AsyncLock, Semaphore},
    time::timeout,
};

#[cfg(windows)]
#[path = "desktop/windows.rs"]
mod channel;
#[cfg(unix)]
#[path = "desktop/unix.rs"]
mod channel;

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub enabled: bool,
    pub read: bool,
    pub send: bool,
    pub cancel: bool,
    pub manage: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            enabled: false,
            read: true,
            send: true,
            cancel: true,
            manage: false,
        }
    }
}

impl Policy {
    fn authorize(self, call: &Call) -> Result<()> {
        ensure!(self.enabled, "controlDisabled");
        let ok = match call {
            Call::View | Call::Monitor | Call::Task(_) => self.read,
            Call::Send { .. } | Call::Submit { .. } | Call::Recipients { manage: false } => {
                self.send
            }
            Call::Cancel { .. } => self.cancel,
            Call::Allow(..) | Call::Recipients { manage: true } => self.manage,
            _ => false,
        };
        ensure!(ok, "forbidden");
        Ok(())
    }
}

#[cfg(test)]
#[path = "desktop/tests.rs"]
mod tests;

const POLICY: &str = "automation.json";
pub struct DesktopHost {
    engine: Arc<AsyncLock<Arc<Engine>>>,
    queue: Arc<Queue>,
    dir: PathBuf,
    policy: RwLock<Policy>,
}

pub async fn request(call: Call, progress: impl FnMut(&Value, &Value)) -> Result<Value> {
    let endpoint = channel::Endpoint::current("")?;
    let mut stream = endpoint.connect().await.context("desktopOffline")?;
    control::request(&mut stream, call, progress).await
}

impl DesktopHost {
    pub fn new(engine: Arc<AsyncLock<Arc<Engine>>>, queue: Arc<Queue>, dir: PathBuf) -> Arc<Self> {
        let policy = fs::read(dir.join(POLICY))
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_default();
        Arc::new(Self {
            engine,
            queue,
            dir,
            policy: RwLock::new(policy),
        })
    }
    pub fn policy(&self) -> Policy {
        *self.policy.read().unwrap_or_else(|e| e.into_inner())
    }
    pub fn set_policy(&self, next: Policy) -> Result<()> {
        let mut current = self.policy.write().unwrap_or_else(|e| e.into_inner());
        let mut f = tempfile::NamedTempFile::new_in(&self.dir)?;
        serde_json::to_writer(&mut f, &next)?;
        f.as_file().sync_all()?;
        f.persist(self.dir.join(POLICY))?;
        *current = next;
        Ok(())
    }
    pub async fn run(self: Arc<Self>) -> Result<()> {
        self.listen(channel::Endpoint::current("")?).await
    }
    async fn listen(self: Arc<Self>, endpoint: channel::Endpoint) -> Result<()> {
        let mut listener = endpoint.bind().await?;
        let limit = Arc::new(Semaphore::new(24));
        loop {
            let permit = limit.clone().acquire_owned().await?;
            let Some(s) = listener.accept().await? else {
                continue;
            };
            let host = self.clone();
            tokio::spawn(async move {
                let _permit = permit;
                let _ = host.serve(s).await;
            });
        }
    }
    async fn serve(&self, mut stream: impl AsyncRead + AsyncWrite + Unpin) -> Result<()> {
        let call = timeout(Duration::from_secs(8), control::read_packet(&mut stream)).await??;
        let response = match self.dispatch(call, &mut stream).await {
            Ok(v) => json!({"result":v}),
            Err(e) => {
                let raw = e.to_string();
                let code = match raw.as_str() {
                    "controlDisabled" | "forbidden" | "protected" | "filename" | "taskMissing"
                    | "allow" | "file" | "finished" | "unknown" | "limit" => raw,
                    _ => Engine::public_error(&e),
                };
                json!({"error":code})
            }
        };
        control::write_packet(&mut stream, &response).await
    }
    async fn dispatch(
        &self,
        call: Call,
        s: &mut (impl AsyncRead + AsyncWrite + Unpin),
    ) -> Result<Value> {
        let engine = self.engine.read().await;
        self.policy().authorize(&call)?;
        let app = engine.clone();
        match call {
            Call::View | Call::Monitor => {
                let mut v = app.view();
                v.as_object_mut().context("invalid")?.retain(|k, _| {
                    matches!(
                        k.as_str(),
                        "id" | "me"
                            | "owner"
                            | "internet"
                            | "devices"
                            | "inbox"
                            | "center"
                            | "revoked"
                            | "jobs"
                            | "recent"
                            | "autoAll"
                    )
                });
                if let Some(center) = v["center"].as_object_mut() {
                    center.remove("relay");
                }
                v["role"] = json!("desktop");
                v["hostVersion"] = json!(env!("CARGO_PKG_VERSION"));
                v["canDetach"] = json!(true);
                v["monitor"] = json!(true);
                v["inboxAvailable"] = json!(app.inbox().is_dir());
                v["tasks"] = self.queue.tasks(true);
                v["taskHistory"] = self.queue.tasks(false);
                v["config"] = json!({"auto-receive":if v["autoAll"]==true{"all"}else{"selected"},
                    "name":v["me"],"receive-dir":v["inbox"],"internet":v["internet"]});
                if matches!(call, Call::Monitor) {
                    v["lists"] = app.active_lists();
                }
                Ok(v)
            }
            Call::Recipients { .. } => {
                let v = app.view();
                let peers = v["devices"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|d| {
                        json!({
                            "id":d["id"],"name":d["name"],"online":d["online"]
                        })
                    })
                    .collect::<Vec<_>>();
                Ok(json!({"devices":peers,"me":v["me"],"canDetach":true}))
            }
            Call::Task(id) => self.queue.task(&app, &id),
            Call::Cancel { id, whole } => {
                self.queue.cancel(&app, &id, whole)?;
                Ok(json!({"id":id,"whole":whole}))
            }
            Call::Allow(id, allow) => {
                let v = app.view();
                ensure!(v["autoAll"] != true, "allow");
                let d = v["devices"]
                    .as_array()
                    .and_then(|list| list.iter().find(|d| d["id"] == id))
                    .context("unknown")?;
                ensure!(d["guest"] != true && d["kind"] != "web", "forbidden");
                app.preference(&id, d["name"].as_str().context("name")?, allow)?;
                Ok(json!({"id":id,"auto":allow}))
            }
            Call::Submit { peer, paths } => {
                let paths = control::validate(&app, &peer, paths, &self.dir)?;
                self.queue.submit(app, peer, paths)
            }
            Call::Send { peer, paths } => {
                let paths = control::validate(&app, &peer, paths, &self.dir)?;
                control::transfer(&self.queue, &app, &peer, paths, s).await
            }
            _ => bail!("forbidden"),
        }
    }
}
