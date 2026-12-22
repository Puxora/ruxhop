use crate::settings::{Paths, Role, Settings};
use anyhow::{Context, Result, bail, ensure};
pub use ruxhop_client::control::Call;
use ruxhop_client::control::{self, read_packet, write_packet};
use ruxhop_client::send::Queue;
use ruxhop_core::Engine;
use serde_json::{Value, json};
use std::{fs::File, path::PathBuf, sync::Arc, time::Duration};
use tokio::{
    net::UnixStream,
    sync::{Notify, RwLock},
    time::timeout,
};

struct Runtime {
    engine: Arc<Engine>,
    config: Settings,
}

pub struct Host {
    _lock: File,
    paths: Paths,
    role: Role,
    runtime: RwLock<Runtime>,
    queue: Arc<Queue>,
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
            queue: Arc::default(),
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
        v["tasks"] = self.queue.tasks(true);
        v["taskHistory"] = self.queue.tasks(false);
        v["canDetach"] = json!(self.role == Role::Background);
        v["hostVersion"] = json!(env!("CARGO_PKG_VERSION"));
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
                self.queue
                    .cancel(&self.runtime.read().await.engine, &id, whole)?;
                return Ok(json!({"id":id, "whole":whole}));
            }
            Call::Answer(ref id, yes) => {
                self.answer(id, yes).await?;
                return Ok(json!({}));
            }
            Call::Task(id) => return self.queue.task(&self.runtime.read().await.engine, &id),
            Call::Recipients { .. } => bail!("invalid"),
            Call::Send { peer, paths } => {
                let rt = self.runtime.read().await;
                let paths = control::validate(&rt.engine, &peer, paths, &self.paths.root)?;
                return control::transfer(&self.queue, &rt.engine, &peer, paths, stream).await;
            }
            Call::Submit { peer, paths } => {
                ensure!(self.role == Role::Background, "detachUnavailable");
                let rt = self.runtime.read().await;
                let paths = control::validate(&rt.engine, &peer, paths, &self.paths.root)?;
                return self.queue.submit(rt.engine.clone(), peer, paths);
            }
            _ => {}
        }
        let mut rt = self
            .runtime
            .try_write()
            .map_err(|_| anyhow::anyhow!("busy"))?;
        ensure!(!self.queue.running(), "busy");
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
                    matches!(
                        credentials["op"].as_str(),
                        Some("login" | "redeem" | "connect")
                    ),
                    "invalid"
                );
                cfg.name = name.clone();
                cfg.validate(&self.paths)?;
                credentials["name"] = json!(name);
                if credentials["op"] == "connect" {
                    if let Some(internet) = internet {
                        cfg.internet = internet;
                    }
                    self.apply(&mut rt, cfg).await?;
                    return rt.engine.connection_action(credentials).await;
                }
                app.directory_action(credentials).await?;
                self.queue.forget_tasks();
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
                self.queue.forget_tasks();
            }
            Call::Set(key, value) if key == "pool" => {
                ensure!(!app.busy(), "busy");
                let community = match value.as_str() {
                    "on" => true,
                    "off" => false,
                    _ => anyhow::bail!("invalid"),
                };
                app.directory_action(json!({"op":"pool","community":community}))
                    .await?;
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
            Call::InviteConnection(url) => {
                let view = app.view();
                if !view["center"].is_null() {
                    return app.connection_action(json!({"op":"connection"})).await;
                }
                if view["internet"] == true
                    && let Some(url) = url
                {
                    match app
                        .connection_action(json!({"op":"connectionPeer","url":url,"fresh":true}))
                        .await
                    {
                        Ok(result) => return Ok(result),
                        Err(error) if app.view()["invite"].is_null() => return Err(error),
                        Err(_) => return Ok(app.view()["invite"].clone()),
                    }
                }
                app.invite()?;
                return Ok(app.view()["invite"].clone());
            }
            Call::CancelInvite => {
                app.action(json!({"op":"cancelInvite"}))?;
            }
            Call::Join(ticket, name) => {
                app.begin_join(&ticket, &name, "desktop")?;
            }
            Call::Connect {
                code,
                name,
                url,
                center_only,
            } => {
                return app
                    .connection_action(json!({
                        "op":"connect","code":code,"name":name,"url":url,"centerOnly":center_only,
                        "kind":"desktop",
                    }))
                    .await;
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

    pub async fn request(&self, call: Call, progress: impl FnMut(&Value, &Value)) -> Result<Value> {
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
        control::request(&mut s, call, progress).await
    }
}
