use super::*;
use crate::directory::Directory;
use reqwest::{Client, Url};
use std::time::{Duration, Instant};

mod connections;
mod http;
mod registration;
mod signout;
pub(crate) use http::Http;
pub use http::{CenterProxy, CenterRoute, center_client_builder};
pub(crate) use registration::RegistrationConflict;

pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
pub(crate) const ISSUE_TIMEOUT: Duration =
    http::AUTHORIZATION_REQUEST_TIMEOUT.saturating_add(Duration::from_secs(2));
const PEER_DIRECTORY_REFRESH_INTERVAL: Duration = Duration::from_secs(2);
const PEER_DIRECTORY_WAIT: Duration = Duration::from_millis(800);

pub(crate) fn origin(value: &str) -> Result<String> {
    let url = Url::parse(value).context("address")?;
    ensure!(
        matches!(url.scheme(), "http" | "https")
            && url.host().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && url.path() == "/",
        "address"
    );
    Ok(url.origin().ascii_serialization())
}
async fn post(client: &Client, url: &str, packet: &Value) -> Result<Value> {
    let mut response = client
        .post(url)
        .header("Content-Type", "application/json")
        .body(serde_json::to_vec(packet)?)
        .send()
        .await?;
    let status = response.status().as_u16();
    ensure!(status != 504, "gatewayTimeout");
    let mut body = vec![];
    while let Some(chunk) = response.chunk().await? {
        ensure!(body.len() + chunk.len() <= 65536, "invalid");
        body.extend_from_slice(&chunk);
    }
    let response: Value = serde_json::from_slice(&body)?;
    ensure!(
        (status == 200 && response["code"] == 0) || (status >= 400 && response["code"] == status),
        "invalid"
    );
    Ok(response)
}

fn connect_failed(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<reqwest::Error>()
        .is_some_and(reqwest::Error::is_connect)
}

fn request_error(error: &anyhow::Error, op: &str) -> &'static str {
    if matches!(op, "redeem" | "grant") && connect_failed(error) {
        "centerConnect"
    } else if matches!(
        error.to_string().as_str(),
        "centerTimeout" | "gatewayTimeout"
    ) || error
        .downcast_ref::<reqwest::Error>()
        .is_some_and(reqwest::Error::is_timeout)
    {
        "centerTimeout"
    } else {
        "centerOffline"
    }
}

fn check_response(response: &Value) -> Result<()> {
    match response["code"].as_u64() {
        Some(0) => Ok(()),
        Some(401) => anyhow::bail!("credentials"),
        Some(408) => anyhow::bail!("clock"),
        Some(409) => anyhow::bail!("conflict"),
        Some(429) => anyhow::bail!("rate"),
        Some(422) => anyhow::bail!("invalid"),
        _ => anyhow::bail!("centerOffline"),
    }
}

async fn redeem(client: &Client, url: &str, packet: &Value) -> Result<Value> {
    tokio::time::timeout(REQUEST_TIMEOUT, async {
        match post(client, url, packet).await {
            // A connection error occurs before the signed request reaches the center.
            Err(error) if connect_failed(&error) => post(client, url, packet).await,
            result => result,
        }
    })
    .await
    .context("centerTimeout")?
}

impl Engine {
    async fn issuance_guard(&self) -> Result<tokio::sync::MutexGuard<'_, ()>> {
        // The HTTP deadline starts after serialization. Bound the queue separately.
        tokio::time::timeout(
            ISSUE_TIMEOUT - http::AUTHORIZATION_REQUEST_TIMEOUT,
            self.http.issuing.lock(),
        )
        .await
        .context("busy")
    }

    pub async fn directory_action(&self, args: Value) -> Result<Value> {
        if args["op"] == "grant" {
            return self.issue_grant().await;
        }
        self.directory_action_inner(args, false, None).await
    }

    // The desktop can publish the committed local view while the exclusive
    // session guard is still protecting the transport switch.
    pub async fn sign_out(
        &self,
        local_only: bool,
        on_leave: impl FnOnce() + Send + 'static,
    ) -> Result<()> {
        let request = if local_only {
            json!({"op":"leave"})
        } else {
            json!({"op":"remove","target":self.id()})
        };
        self.directory_action_inner(request, false, Some(Box::new(on_leave)))
            .await?;
        Ok(())
    }

    // Issuing a code neither changes the roster nor needs to stop a heartbeat.
    // Keep the registration private and discard late replies after a session change.
    async fn issue_grant(&self) -> Result<Value> {
        let session = || {
            self.lock()
                .disk
                .center
                .as_ref()
                .filter(|c| !c.blocked && !c.temporary)
                .map(|c| (c.url.clone(), c.registration.clone()))
        };
        let identity = session().context("removed")?;
        let _guard = self.issuance_guard().await?;
        let current = || !self.ep().is_closed() && session().as_ref() == Some(&identity);
        ensure!(current(), "removed");
        let result = self
            .center_request(
                "grant",
                &origin(&identity.0)?,
                "/v1/grant/create",
                json!({"nonce":state::token(),"time":now(),"registration":identity.1}),
            )
            .await;
        ensure!(current(), "removed");
        let response = result.map_err(|error| {
            let code = request_error(&error, "grant");
            error.context(code)
        })?;
        if response["code"] == 403 {
            // Let the serialized, authenticated roster update invalidate the session.
            self.directory_wake.notify_one();
            anyhow::bail!("removed")
        }
        check_response(&response)?;
        Ok(response["data"].clone())
    }

    async fn directory_action_inner(
        &self,
        args: Value,
        background: bool,
        on_leave: Option<Box<dyn FnOnce() + Send>>,
    ) -> Result<Value> {
        let mut cancel = background.then(|| self.heartbeat_cancel.subscribe());
        let _guard = if let Some(cancel) = cancel.as_mut() {
            // A peer can ask for a roster while a foreground request holds the lock.
            tokio::select! {
                biased;
                _ = cancel.changed() => return Ok(json!({})),
                _ = self.closed() => return Ok(json!({})),
                guard = self.management.lock() => guard,
            }
        } else {
            self.heartbeat_cancel
                .send_modify(|epoch| *epoch = epoch.wrapping_add(1));
            self.management.lock().await
        };
        ensure!(!self.ep().is_closed(), "busy");
        let op = args["op"].as_str().context("invalid")?;
        let current = self.lock().disk.center.clone();
        let login = matches!(op, "login" | "redeem");
        let signout = op == "remove" && args["target"] == self.id();
        if op == "leave" || (signout && current.as_ref().is_some_and(|c| c.blocked)) {
            ensure!(current.as_ref().is_some_and(|c| c.blocked), "invalid");
            return self.finish_signout(on_leave).await;
        }
        if signout {
            let directory = current.as_ref().context("invalid")?;
            let url = origin(&directory.url)?;
            let result = self.remove_registration(&url, directory).await;
            if result
                .as_ref()
                .is_ok_and(|reply| reply["code"] == 0 || reply["code"] == 403)
            {
                return self.finish_signout(on_leave).await;
            }
            return self
                .apply_center_result(result, false, op, current, url)
                .await;
        }
        let mut payload = json!({"nonce":state::token(),"time":now()});
        let url = if login {
            let joining = self.lock().joining.is_some();
            ensure!(
                current.as_ref().is_none_or(|c| c.blocked) && !joining && !self.busy(),
                "busy"
            );
            payload["kind"] = json!(if cfg!(any(target_os = "ios", target_os = "android")) {
                "phone"
            } else {
                "desktop"
            });
            payload["name"] = args["name"].clone();
            origin(args["url"].as_str().context("address")?)?
        } else {
            let c = current.as_ref().context("invalid")?;
            ensure!(!c.blocked, "removed");
            payload["registration"] = json!(c.registration);
            origin(&c.url)?
        };
        let (operation, path) = match op {
            "login" => {
                payload["username"] = args["username"].clone();
                payload["password"] = args["password"].clone();
                ("login", "/v1/auth/login")
            }
            "redeem" => {
                payload["token"] = args["token"].clone();
                ("redeem", "/v1/auth/redeem")
            }
            "list" => {
                if current.as_ref().is_some_and(|c| c.pool.is_some()) && self.busy() {
                    payload["transferring"] = json!(true);
                }
                (
                    if background { "heartbeat" } else { "list" },
                    "/v1/device/list",
                )
            }
            "pool" => {
                ensure!(!self.busy(), "busy");
                let pool = current
                    .as_ref()
                    .and_then(|c| c.pool.as_ref())
                    .context("invalid")?;
                payload["community"] = json!(args["community"].as_bool().context("invalid")?);
                payload["region"] = json!(args["region"].as_str().unwrap_or(&pool.region));
                ("pool", "/v1/pool/preference/update")
            }
            "rename" => {
                payload["name"] = args["name"].clone();
                payload["target"] = args["target"].clone();
                ("rename", "/v1/device/rename")
            }
            "remove" => {
                payload["target"] = args["target"].clone();
                ("remove", "/v1/device/remove")
            }
            "link" => {
                payload["provider"] = args["provider"].clone();
                payload["proof"] = args["proof"].clone();
                ("link", "/v1/oauth/link/confirm")
            }
            _ => anyhow::bail!("invalid"),
        };
        let request = async {
            if op == "redeem" {
                self.redeem_registration(&url, payload).await
            } else {
                self.center_request(operation, &url, path, payload).await
            }
        };
        let result = if let Some(rx) = cancel.as_mut() {
            tokio::select! {
                res = request => res,
                _ = rx.changed() => return Ok(json!({})),
                _ = self.closed() => return Ok(json!({})),
            }
        } else {
            request.await
        };
        self.apply_center_result(result, login, op, current, url)
            .await
    }
    async fn finish_signout(&self, on_leave: Option<Box<dyn FnOnce() + Send>>) -> Result<Value> {
        ensure!(!self.ep().is_closed(), "busy");
        self.leave_directory()?;
        if let Some(notify) = on_leave {
            notify();
        }
        let started = Instant::now();
        let result = self.refresh_transport().await;
        self.record_center_time(
            "rebind",
            started,
            if result.is_ok() { "0" } else { "failed" },
        );
        result?;
        Ok(json!({}))
    }
    async fn apply_center_result(
        &self,
        result: Result<Value>,
        login: bool,
        op: &str,
        current: Option<Directory>,
        url: String,
    ) -> Result<Value> {
        ensure!(!self.ep().is_closed(), "busy");
        let response = result.map_err(|error| {
            if !login {
                self.lock().disconnected = true;
            }
            let code = match error.to_string().as_str() {
                "registrationPending" => "registrationPending",
                "credentials" => "credentials",
                _ => request_error(&error, op),
            };
            error.context(code)
        })?;
        if response["code"] == 403 && !login {
            self.block_directory();
            anyhow::bail!("removed")
        }
        if login && let Some(conflict) = RegistrationConflict::from_response(&response) {
            return Err(conflict.into());
        }
        check_response(&response)?;
        let data = &response["data"];
        let mut next: Directory = serde_json::from_value(data.clone())?;
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        next.select_login_identity(data["login_provider"].as_str());
        next.url = url;
        if let Some(old) = current
            && !login
        {
            ensure!(
                old.registration == next.registration && old.account == next.account,
                "invalid"
            );
        }
        if !login && op == "list" && self.busy() {
            // Preserve a live direct transfer while the center replaces an offline relay.
            next.relay = self
                .lock()
                .disk
                .center
                .as_ref()
                .and_then(|c| c.relay.clone());
        }
        self.update_directory(next)?;
        self.refresh_transport().await?;
        Ok(json!({}))
    }
    pub(crate) async fn refresh_directory_for_peer(&self, peer: &str) {
        let mut updates = self.directory_updates.subscribe();
        let me = self.id();
        {
            let mut state = self.lock();
            if state
                .disk
                .center
                .as_ref()
                .is_none_or(|center| !center.valid())
                || state.trusted(&me, peer)
            {
                return;
            }
            let now = Instant::now();
            if state
                .peer_directory_refresh_at
                .is_none_or(|last| now.duration_since(last) >= PEER_DIRECTORY_REFRESH_INTERVAL)
            {
                state.peer_directory_refresh_at = Some(now);
                // Reuse the signed heartbeat and coalesce requests from concurrent peers.
                self.directory_wake.notify_one();
            }
        }
        let _ = tokio::time::timeout(PEER_DIRECTORY_WAIT, async {
            loop {
                let pending = {
                    let state = self.lock();
                    state.disk.center.as_ref().is_some_and(Directory::valid)
                        && !state.trusted(&me, peer)
                };
                if !pending || updates.changed().await.is_err() {
                    break;
                }
            }
        })
        .await;
    }

    pub(crate) fn heartbeat(self: &Arc<Self>) {
        let app = self.clone();
        tokio::spawn(async move {
            let mut retry = 1;
            loop {
                let active = app.lock().disk.center.as_ref().is_some_and(|c| !c.blocked);
                let delay = if active
                    && app
                        .directory_action_inner(json!({"op":"list"}), true, None)
                        .await
                        .is_err()
                {
                    let delay = retry;
                    retry = (retry * 2).min(15);
                    delay
                } else {
                    retry = 1;
                    15
                };
                tokio::select! {
                    _=app.closed()=>break,
                    _=app.directory_wake.notified()=>{},
                    _=tokio::time::sleep(Duration::from_secs(delay))=>{}
                }
            }
        });
    }
}
#[tokio::test]
async fn redemption_with_an_incomplete_reply_is_not_replayed() {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let service = tokio::spawn(async move {
        let (mut socket, _) = tokio::time::timeout(Duration::from_secs(2), listener.accept())
            .await
            .unwrap()
            .unwrap();
        let mut request = [0; 4096];
        let size = socket.read(&mut request).await.unwrap();
        assert!(request[..size].starts_with(b"POST /v1/auth/redeem "));
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 128\r\nConnection: close\r\n\r\n{")
            .await
            .unwrap();
        socket.shutdown().await.unwrap();
        drop(socket);
        assert!(
            tokio::time::timeout(Duration::from_millis(250), listener.accept())
                .await
                .is_err()
        );
    });
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = Client::builder().build().unwrap();
    let error = redeem(
        &client,
        &format!("http://{address}/v1/auth/redeem"),
        &json!({"fixture": "signed envelope"}),
    )
    .await
    .unwrap_err();
    assert!(!connect_failed(&error));
    service.await.unwrap();
}

#[test]
fn transport_boundary() {
    for url in [
        "ftp://127.0.0.1",
        "https://user@host.com",
        "https://host.com/x",
        "https://host.com/?a=1",
    ] {
        assert!(origin(url).is_err());
    }
    assert_eq!(
        origin("http://192.168.1.10:8000/").unwrap(),
        "http://192.168.1.10:8000"
    );
    assert_eq!(
        origin("https://example.org:8443/").unwrap(),
        "https://example.org:8443"
    );
}
