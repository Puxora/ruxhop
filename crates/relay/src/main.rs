mod bridge;
mod control;
mod limits;

#[cfg(test)]
mod tests;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock, Weak},
    time::Duration,
};

use anyhow::{Result, ensure};
use axum::{
    Router,
    extract::{
        State,
        ws::{WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode, header::ACCESS_CONTROL_ALLOW_ORIGIN},
    response::{IntoResponse, Response},
    routing::get,
};
use iroh_relay::{
    KeyCache,
    http::ProtocolVersion,
    protos::handshake,
    server::{
        Access, Metrics, OnDisconnectGuard, RelayUrls, client::Config as ClientConfig,
        clients::Clients, streams::RelayedStream,
    },
};
use tokio::{
    net::TcpListener,
    sync::Semaphore,
    time::{sleep, timeout},
};

use control::{Center, Config, Ticket};
use limits::{Quota, Rate};

// Keep a separate Iroh routing table for each anonymous account. Even a
// client that knows a foreign public key cannot route packets to that key.
struct Group {
    clients: Clients,
    upload: Rate,
    download: Rate,
}

struct Node {
    center: Center,
    urls: RelayUrls,
    slots: Arc<Semaphore>,
    metrics: Arc<Metrics>,
    groups: Mutex<HashMap<String, Weak<Group>>>,
    upload: Rate,
    download: Rate,
    quota: Quota,
}

impl Node {
    async fn new(cfg: Config) -> Result<Self> {
        Ok(Self {
            urls: RelayUrls::new([cfg.public.as_str().parse()?])?,
            slots: Arc::new(Semaphore::new(cfg.capacity)),
            metrics: Arc::default(),
            groups: Mutex::default(),
            upload: Rate::new(cfg.mbps),
            download: Rate::new(cfg.mbps),
            quota: Quota::open(cfg.ledger.clone(), cfg.quota).await?,
            center: Center::new(cfg)?,
        })
    }

    fn group(&self, ticket: &Ticket) -> Arc<Group> {
        let mut groups = self.groups.lock().unwrap();
        if let Some(group) = groups.get(&ticket.account).and_then(Weak::upgrade) {
            return group;
        }
        groups.retain(|_, group| group.strong_count() > 0);
        let group = Arc::new(Group {
            clients: Clients::default(),
            upload: Rate::new(ticket.mbps),
            download: Rate::new(ticket.mbps),
        });
        groups.insert(ticket.account.clone(), Arc::downgrade(&group));
        group
    }

    async fn connect(
        &self,
        mut pipe: bridge::Pipe,
        group: &OnceLock<Arc<Group>>,
    ) -> Result<(String, Ticket)> {
        let proof = handshake::serverside_url_bound(&mut pipe, None, &self.urls).await?;
        let endpoint = proof.client_key.to_string();
        let ticket = match self.center.authorize(&endpoint).await {
            Ok(ticket) => ticket,
            Err(err) => {
                let _ = proof
                    .authorize_if(Access::Deny { reason: None }, &mut pipe)
                    .await;
                return Err(err);
            }
        };
        let key = proof.authorize_if(Access::Allow, &mut pipe).await?;
        let account = group.get_or_init(|| self.group(&ticket));
        let stream = RelayedStream::new(pipe, KeyCache::new(128));
        let config = ClientConfig::new(OnDisconnectGuard::empty(key), stream, ProtocolVersion::V3);
        account.clients.register(config, self.metrics.clone());
        Ok((endpoint, ticket))
    }

    async fn serve(&self, socket: WebSocket) -> Result<()> {
        let (pipe, bridge) = bridge::pair();
        let group = OnceLock::new();
        let admission = async {
            let (id, ticket) =
                timeout(Duration::from_secs(12), self.connect(pipe, &group)).await??;
            loop {
                sleep(Duration::from_secs(if cfg!(test) { 1 } else { 30 })).await;
                ensure!(
                    self.center.authorize(&id).await? == ticket,
                    "assignment changed"
                );
            }
        };
        tokio::select! {
            result = bridge.run(socket, self, &group) => result,
            result = admission => result,
        }
    }

    async fn report(&self, accepting: bool) -> Result<()> {
        let used = self.center.config.capacity - self.slots.available_permits();
        self.center.heartbeat(used, &self.quota, accepting).await
    }
}

async fn upgrade(
    State(node): State<Arc<Node>>,
    ws: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
    let slot = node
        .slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if node.quota.exhausted(node.quota.usage().await) {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    let ws = ws
        .protocols([ProtocolVersion::V3.to_str()])
        .max_message_size(1 << 20)
        .max_frame_size(1 << 20);
    if ws.selected_protocol().is_none() {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(ws.on_upgrade(move |socket| async move {
        let _slot = slot;
        let _ = node.serve(socket).await;
    }))
}

async fn probe(headers: HeaderMap) -> Response {
    let mut response = StatusCode::NO_CONTENT.into_response();
    if let Some(challenge) = headers
        .get("x-iroh-challenge")
        .and_then(|v| v.to_str().ok())
        && (1..64).contains(&challenge.len())
        && let Ok(value) = format!("response {challenge}").parse()
    {
        response.headers_mut().insert("x-iroh-response", value);
    }
    response
}

fn router(node: Arc<Node>) -> Router {
    Router::new()
        .route(
            "/ping",
            get(|| async { [(ACCESS_CONTROL_ALLOW_ORIGIN, "*")] }),
        )
        .route("/generate_204", get(probe))
        .route("/relay", get(upgrade))
        .with_state(node)
}

#[tokio::main]
async fn main() -> Result<()> {
    let _ = (*iroh_relay::tls::default_provider())
        .clone()
        .install_default();
    let node = Arc::new(Node::new(Config::load()?).await?);
    let listener = TcpListener::bind(node.center.config.address).await?;
    node.center.enroll().await?;
    node.report(true).await?;
    eprintln!("RuxHop relay {} ready", env!("CARGO_PKG_VERSION"));
    let control = node.clone();
    tokio::spawn(async move {
        loop {
            sleep(Duration::from_secs(15)).await;
            if control.report(true).await.is_err() {
                eprintln!("Relay heartbeat failed");
            }
        }
    });
    tokio::select! {
        result = axum::serve(listener, router(node.clone())) => result?,
        _ = shutdown() => { let _ = node.report(false).await; }
    }
    Ok(())
}

async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            tokio::select! { _ = terminate.recv() => (), _ = tokio::signal::ctrl_c() => () }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
