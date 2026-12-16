use crate::settings::{Paths, Role, Settings};
use anyhow::{Context, Result, bail, ensure};
use ruxhop_client::send::Queue;
use ruxhop_core::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs::File, path::PathBuf, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
    sync::{Notify, RwLock},
    time::{sleep, timeout},
};

#[derive(Serialize, Deserialize)]
pub enum Call {
    View,
    Monitor,
    Cancel {
        id: String,
        whole: bool,
    },
    Login {
        name: String,
        credentials: Value,
        internet: Option<bool>,
    },
    Logout,
    Set(String, String),
    Allow(String, bool),
    Senders(Vec<String>),
    Create(String),
    Invite,
    CancelInvite,
    Join(String, String),
    Revoke(String),
    Answer(String, bool),
    Send {
        peer: String,
        paths: Vec<PathBuf>,
    },
    Stop,
}

struct Runtime {
    engine: Arc<Engine>,
    config: Settings,
}

pub struct Host {
    _lock: File,
    paths: Paths,
    role: Role,
    runtime: RwLock<Runtime>,
    sending: tokio::sync::Mutex<()>,
    pub shutdown: Notify,
}

impl Host {
    pub async fn open(paths: Paths, role: Role, dir: Option<PathBuf>) -> Result<Arc<Self>> {
        let lock = paths.acquire()?;
        let mut config = paths.read()?;
        if let Some(dir) = dir {
            config.receive_dir = dir;
        }
        let engine = config.open(&paths, role).await?;
        Ok(Arc::new(Self {
            _lock: lock,
            paths,
            role,
            runtime: RwLock::new(Runtime { engine, config }),
            sending: tokio::sync::Mutex::new(()),
            shutdown: Notify::new(),
        }))
    }

    pub async fn close(&self) {
        self.runtime.read().await.engine.close().await;
    }

    pub async fn subscribe(&self) -> tokio::sync::broadcast::Receiver<Value> {
        self.runtime.read().await.engine.subscribe_incoming()
    }

    pub async fn answer(&self, id: &str, yes: bool) -> Result<()> {
        self.runtime.read().await.engine.answer(id, yes)
    }

    pub async fn view(&self) -> Value {
        let current = self.runtime.read().await;
        let mut v = current.engine.view();
        let object = v.as_object_mut().expect("engine snapshot");
        for key in ["clipboard", "clipboardSeq", "autoAll"] {
            object.remove(key);
        }
        v["role"] = json!(self.role);
        v["monitor"] = json!(true);
        v["inboxAvailable"] = json!(
            current.engine.inbox().is_dir()
                && rustix::fs::access(
                    current.engine.inbox(),
                    rustix::fs::Access::WRITE_OK | rustix::fs::Access::EXEC_OK
                )
                .is_ok()
        );
        v["config"] = json!(current.config);
        if let Some(name) = v["me"].as_str().map(str::to_owned) {
            v["config"]["name"] = json!(name);
        }
        v
    }

    async fn apply(&self, rt: &mut Runtime, next: Settings) -> Result<()> {
        next.validate(&self.paths)?;
        let previous = rt.config.clone();
        if self.role == Role::Foreground {
            // A temporary --dir must never leak into the durable settings.
            bail!("foreground");
        }
        if previous.internet != next.internet
            || previous.receive_dir != next.receive_dir
            || previous.auto_receive != next.auto_receive
            || previous.max_size != next.max_size
            || previous.min_free != next.min_free
        {
            ensure!(
                !rt.engine.busy() && rt.engine.view()["invite"].is_null(),
                "busy"
            );
            rt.engine.close().await;
            match next.open(&self.paths, self.role).await {
                Ok(engine) => rt.engine = engine,
                Err(err) => {
                    rt.engine = previous.open(&self.paths, self.role).await?;
                    return Err(err);
                }
            }
        }
        if let Err(err) = next.save(&self.paths) {
            rt.engine.close().await;
            rt.engine = previous.open(&self.paths, self.role).await?;
            return Err(err);
        }
        rt.config = next;
        Ok(())
    }

    async fn dispatch(&self, call: Call, stream: &mut UnixStream) -> Result<Value> {
        match call {
            Call::View => return Ok(self.view().await),
            Call::Monitor => {
                let mut view = self.view().await;
                if view["jobs"].as_array().is_some_and(|js| !js.is_empty()) {
                    view["lists"] = self.runtime.read().await.engine.active_lists();
                }
                return Ok(view);
            }
            Call::Cancel { id, whole } => {
                self.runtime
                    .read()
                    .await
                    .engine
                    .cancel_transfer(&id, whole)?;
                return Ok(json!({"id":id, "whole":whole}));
            }
            Call::Answer(ref id, yes) => {
                self.answer(id, yes).await?;
                return Ok(json!({}));
            }
            Call::Send { peer, paths } => {
                let _sending = self
                    .sending
                    .try_lock()
                    .map_err(|_| anyhow::anyhow!("busy"))?;
                let rt = self.runtime.read().await;
                return transfer(&rt.engine, &peer, paths, stream).await;
            }
            _ => {}
        }
        let mut rt = self
            .runtime
            .try_write()
            .map_err(|_| anyhow::anyhow!("busy"))?;
        let app = rt.engine.clone();
        let mut cfg = rt.config.clone();
        match call {
            Call::Login {
                name,
                mut credentials,
                internet,
            } => {
                ensure!(!app.busy() && self.role != Role::Foreground, "busy");
                ensure!(
                    matches!(credentials["op"].as_str(), Some("login" | "redeem")),
                    "invalid"
                );
                cfg.name = name.clone();
                cfg.validate(&self.paths)?;
                credentials["name"] = json!(name);
                app.directory_action(credentials).await?;
                if let Some(internet) = internet {
                    cfg.internet = internet;
                }
                self.apply(&mut rt, cfg).await?;
            }
            Call::Logout => {
                ensure!(!app.busy(), "busy");
                let v = app.view();
                ensure!(!v["center"].is_null(), "notLoggedIn");
                let request = if v["center"]["blocked"] == true {
                    json!({"op":"leave"})
                } else {
                    json!({"op":"remove","target":app.id()})
                };
                app.directory_action(request).await?;
            }
            Call::Set(key, value) => {
                cfg.set(&key, &value)?;
                cfg.validate(&self.paths)?;
                ensure!(self.role != Role::Foreground, "foreground");
                if key == "name" {
                    let v = app.view();
                    if !v["center"].is_null() {
                        app.directory_action(
                            json!({"op":"rename","target":app.id(),"name":cfg.name}),
                        )
                        .await?;
                    } else if !v["owner"].is_null() {
                        app.rename_group_owner(&cfg.name)?;
                    }
                }
                self.apply(&mut rt, cfg).await?;
            }
            Call::Allow(peer, allow) => {
                ensure!(cfg.auto_receive == crate::settings::Mode::Selected, "allow");
                let view = app.view();
                let device = view["devices"]
                    .as_array()
                    .context("unknown")?
                    .iter()
                    .find(|v| v["id"] == peer)
                    .context("unknown")?;
                app.preference(&peer, device["name"].as_str().context("name")?, allow)?;
            }
            Call::Senders(ids) => {
                if cfg.auto_receive == crate::settings::Mode::Selected {
                    app.set_auto_senders(ids)?;
                } else {
                    ensure!(self.role != Role::Foreground && !app.busy(), "busy");
                    let view = app.view();
                    let previous = crate::status::sorted(&view)
                        .into_iter()
                        .filter(|d| d["auto"] == true)
                        .filter_map(|d| d["id"].as_str().map(str::to_owned))
                        .collect();
                    app.set_auto_senders(ids)?;
                    cfg.auto_receive = crate::settings::Mode::Selected;
                    if let Err(error) = self.apply(&mut rt, cfg).await {
                        rt.engine.set_auto_senders(previous)?;
                        return Err(error);
                    }
                }
            }
            Call::Create(name) => {
                app.create(&name, "desktop")?;
            }
            Call::Invite => {
                ensure!(app.view()["center"].is_null(), "bound");
                app.invite()?;
            }
            Call::CancelInvite => {
                app.action(json!({"op":"cancelInvite"}))?;
            }
            Call::Join(ticket, name) => {
                app.begin_join(&ticket, &name, "desktop")?;
            }
            Call::Revoke(peer) => {
                app.revoke(&peer)?;
            }
            Call::Stop => {
                ensure!(self.role == Role::Background, "foreground");
                ensure!(!app.busy() && app.view()["invite"].is_null(), "busy");
                return Ok(json!({"stopped":true}));
            }
            _ => unreachable!(),
        }
        Ok(json!({}))
    }

    pub async fn serve(&self, mut stream: UnixStream, observer: bool) -> Result<()> {
        let call = timeout(Duration::from_secs(8), read_packet::<Call>(&mut stream)).await??;
        if observer && !matches!(call, Call::View | Call::Monitor | Call::Cancel { .. }) {
            return write_packet(&mut stream, &json!({"error":"busy"})).await;
        }
        let stop = matches!(call, Call::Stop);
        let answer = self.dispatch(call, &mut stream).await;
        let finished = stop && answer.is_ok();
        let response = match answer {
            Ok(data) => json!({"result":data}),
            Err(err) => json!({"error":crate::ui::code(&err)}),
        };
        write_packet(&mut stream, &response).await?;
        if finished {
            self.shutdown.notify_one();
        }
        Ok(())
    }
}

// The submitting terminal owns cancellation. Loss of its local socket releases
// the current upload, without cancelling another terminal's batch.
async fn transfer(
    app: &Arc<Engine>,
    peer: &str,
    paths: Vec<PathBuf>,
    stream: &mut UnixStream,
) -> Result<Value> {
    ensure!(paths.iter().all(|p| p.is_absolute()), "file");
    let queue = Queue::default();
    let run = queue.run(app.clone(), peer, Some(paths));
    tokio::pin!(run);
    let mut byte = [0u8; 1];
    loop {
        tokio::select! {
            result = &mut run => {
                result?;
                return Ok(queue.attach(json!({}))["batch"].take());
            }
            _ = stream.read(&mut byte) => break,
            _ = sleep(Duration::from_millis(200)) => {
                let view = app.view();
                let job = view["jobs"].as_array().and_then(|jobs| {
                    jobs.iter().find(|j| j["incoming"] == false && j["peer"] == peer)
                });
                let link = view["devices"].as_array()
                    .and_then(|ds| ds.iter().find(|d| d["id"] == peer))
                    .map(|d| &d["link"]);
                let packet = json!({"progress":job, "link":link});
                if write_packet(stream, &packet).await.is_err() {
                    break;
                }
            }
        }
    }
    queue.stop(app)?;
    let _ = run.await;
    bail!("cancelled")
}

const LIMIT: usize = 4 * 1024 * 1024;

async fn read_packet<T: serde::de::DeserializeOwned>(s: &mut UnixStream) -> Result<T> {
    let size = s.read_u32().await? as usize;
    ensure!(size <= LIMIT, "limit");
    let mut buf = zeroize::Zeroizing::new(vec![0; size]);
    s.read_exact(&mut buf).await?;
    Ok(serde_json::from_slice(&buf)?)
}

async fn write_packet(s: &mut UnixStream, value: &impl Serialize) -> Result<()> {
    let body = zeroize::Zeroizing::new(serde_json::to_vec(value)?);
    ensure!(body.len() <= LIMIT, "limit");
    timeout(Duration::from_secs(8), async {
        s.write_u32(body.len() as u32).await?;
        s.write_all(&body).await
    })
    .await??;
    Ok(())
}

pub enum Client {
    Local(Arc<Host>),
    Remote(PathBuf),
}

pub async fn connect(socket: &std::path::Path) -> Result<Option<UnixStream>> {
    match UnixStream::connect(socket).await {
        Ok(s) => {
            ensure!(
                s.peer_cred()?.uid() == rustix::process::geteuid().as_raw(),
                "privateDir"
            );
            Ok(Some(s))
        }
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

impl Client {
    pub async fn open(paths: &Paths) -> Result<Self> {
        paths.prepare()?;
        if connect(&paths.socket).await?.is_some() {
            return Ok(Self::Remote(paths.socket.clone()));
        }
        Ok(Self::Local(
            Host::open(paths.clone(), Role::Once, None).await?,
        ))
    }

    pub async fn close(&self) {
        if let Self::Local(host) = self {
            host.close().await;
        }
    }

    pub async fn call(&self, call: Call) -> Result<Value> {
        self.request(call, |_, _| {}).await
    }

    pub async fn request(
        &self,
        call: Call,
        mut progress: impl FnMut(&Value, &Value),
    ) -> Result<Value> {
        let mut s = match self {
            Self::Local(host) => {
                let (a, b) = UnixStream::pair()?;
                let host = host.clone();
                tokio::spawn(async move {
                    let _ = host.serve(b, false).await;
                });
                a
            }
            Self::Remote(path) => connect(path).await?.context("offline")?,
        };
        write_packet(&mut s, &call).await?;
        loop {
            let mut packet =
                timeout(Duration::from_secs(40), read_packet::<Value>(&mut s)).await??;
            if let Some(err) = packet["error"].as_str() {
                bail!("{}", err);
            }
            if packet.get("result").is_some() {
                return Ok(packet["result"].take());
            }
            progress(&packet["progress"], &packet["link"]);
        }
    }
}
