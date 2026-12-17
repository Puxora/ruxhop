use super::*;
use crate::directory::Directory;
use reqwest::{Client, Url, redirect::Policy};
use std::time::Duration;

fn origin(value: &str) -> Result<String> {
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
async fn post(client: &Client, url: String, packet: Value) -> Result<Value> {
    let mut response = client
        .post(url)
        .header("Content-Type", "application/json")
        .body(serde_json::to_vec(&packet)?)
        .send()
        .await?;
    let status = response.status().as_u16();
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

impl Engine {
    pub async fn directory_action(&self, args: Value) -> Result<Value> {
        self.directory_action_inner(args, false).await
    }

    async fn directory_action_inner(&self, args: Value, background: bool) -> Result<Value> {
        let mut cancel = background.then(|| self.heartbeat_cancel.subscribe());
        let _guard = if background {
            match self.management.try_lock() {
                Ok(guard) => guard,
                Err(_) => return Ok(json!({})),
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
        if op == "leave" {
            ensure!(current.as_ref().is_some_and(|c| c.blocked), "invalid");
            self.leave_directory()?;
            self.refresh_transport().await?;
            return Ok(json!({}));
        }
        let mut payload = json!({"nonce":state::token(),"time":now()});
        let url = if login {
            ensure!(
                current.as_ref().is_none_or(|c| c.blocked) && !self.busy(),
                "busy"
            );
            payload["kind"] = json!(if cfg!(target_os = "ios") {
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
        let path = match op {
            "login" => {
                payload["username"] = args["username"].clone();
                payload["password"] = args["password"].clone();
                "/v1/auth/login"
            }
            "redeem" => {
                payload["token"] = args["token"].clone();
                "/v1/auth/redeem"
            }
            "list" => {
                if current.as_ref().is_some_and(|c| c.pool.is_some()) && self.busy() {
                    payload["transferring"] = json!(true);
                }
                "/v1/device/list"
            }
            "pool" => {
                ensure!(!self.busy(), "busy");
                let pool = current
                    .as_ref()
                    .and_then(|c| c.pool.as_ref())
                    .context("invalid")?;
                payload["community"] = json!(args["community"].as_bool().context("invalid")?);
                payload["region"] = json!(args["region"].as_str().unwrap_or(&pool.region));
                "/v1/pool/preference/update"
            }
            "rename" => {
                payload["name"] = args["name"].clone();
                payload["target"] = args["target"].clone();
                "/v1/device/rename"
            }
            "remove" => {
                payload["target"] = args["target"].clone();
                "/v1/device/remove"
            }
            "link" => {
                payload["provider"] = args["provider"].clone();
                payload["proof"] = args["proof"].clone();
                "/v1/oauth/link/confirm"
            }
            "grant" => "/v1/grant/create",
            _ => anyhow::bail!("invalid"),
        };
        let body = payload.to_string();
        let proof = self
            .ep()
            .secret_key()
            .sign(ruxhop_wire::center_message(path, &body).as_bytes());
        let packet = json!({"id":self.id(),"body":body,"signature":hex::encode(proof.to_bytes())});
        let client = self
            .http
            .get_or_try_init(|| async {
                // Use the same provider as the iroh transport built with tls-ring.
                #[allow(deprecated)]
                let _ = rustls::crypto::ring::default_provider().install_default();
                Client::builder()
                    .redirect(Policy::none())
                    .timeout(Duration::from_secs(10))
                    .build()
            })
            .await?;
        let result = if let Some(rx) = cancel.as_mut() {
            tokio::select! {
                res = post(client, format!("{url}{path}"), packet) => res,
                _ = rx.changed() => return Ok(json!({})),
                _ = self.closed() => return Ok(json!({})),
            }
        } else {
            post(client, format!("{url}{path}"), packet).await
        };
        ensure!(!self.ep().is_closed(), "busy");
        let response = result.map_err(|_| {
            if !login {
                self.lock().disconnected = true;
            }
            anyhow::anyhow!("centerOffline")
        })?;
        match response["code"].as_u64() {
            Some(0) => (),
            Some(403) if !login => {
                self.block_directory();
                anyhow::bail!("removed")
            }
            Some(401) => anyhow::bail!("credentials"),
            Some(408) => anyhow::bail!("clock"),
            Some(409) => anyhow::bail!("conflict"),
            Some(429) => anyhow::bail!("rate"),
            Some(422) => anyhow::bail!("invalid"),
            _ => anyhow::bail!("centerOffline"),
        }
        let data = &response["data"];
        if op == "grant" {
            return Ok(data.clone());
        }
        if op == "remove" && args["target"] == self.id() {
            self.leave_directory()?;
        } else {
            let mut next: Directory = serde_json::from_value(data.clone())?;
            #[cfg(target_os = "windows")]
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
        }
        self.refresh_transport().await?;
        Ok(json!({}))
    }
    pub(crate) fn heartbeat(self: &Arc<Self>) {
        let app = self.clone();
        tokio::spawn(async move {
            loop {
                if app.lock().disk.center.as_ref().is_some_and(|c| !c.blocked) {
                    let _ = app
                        .directory_action_inner(json!({"op":"list"}), true)
                        .await;
                }
                tokio::select! {
                    _=app.closed()=>break,
                    _=tokio::time::sleep(Duration::from_secs(15))=>{}
                }
            }
        });
    }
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
