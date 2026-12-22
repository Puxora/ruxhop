//! OAuth for desktop clients. Only a short-lived challenge-bound ticket
//! crosses the browser's loopback redirect. No provider or device token does.
mod desktop;

use anyhow::{Context, Result, bail, ensure};
use desktop::DesktopHttp;
use reqwest::{Client, RequestBuilder, Url};
use ruxhop_core::{CenterProxy, CenterRoute};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

const PROVIDERS: [&str; 3] = ["linuxdo", "github", "google"];

fn origin(raw: &str) -> Result<String> {
    let url = Url::parse(raw.trim()).context("address")?;
    ensure!(
        matches!(url.scheme(), "http" | "https")
            && url.host().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.path() == "/"
            && url.query().is_none()
            && url.fragment().is_none()
            && url.port() != Some(0),
        "address"
    );
    Ok(url.origin().ascii_serialization())
}

const CENTER_REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

fn client_builder(origin: &str) -> reqwest::ClientBuilder {
    let builder = ruxhop_core::center_client_builder(origin).timeout(CENTER_REQUEST_TIMEOUT);
    // Loopback test servers must not depend on a system proxy's keep-alive policy.
    #[cfg(test)]
    let builder = builder.no_proxy();
    builder
}

fn http(origin: &str, proxy: Option<&CenterProxy>) -> Result<Client> {
    if proxy.is_none() {
        return Ok(client_builder(origin).build()?);
    }
    Ok(CenterRoute::new(origin, proxy)
        .builder()?
        .timeout(CENTER_REQUEST_TIMEOUT)
        .build()?)
}

fn center_request_error(error: reqwest::Error) -> anyhow::Error {
    let code = if error.is_timeout() {
        "centerTimeout"
    } else {
        "centerOffline"
    };
    anyhow::Error::new(error).context(code)
}

async fn request(req: RequestBuilder, discovery: bool) -> Result<Value> {
    let response = req.send().await.map_err(center_request_error)?;
    match response.status().as_u16() {
        // Early centers enforce a request body even on GET, returning 413.
        404 | 413 if discovery => return Ok(Value::Null),
        408 | 504 => bail!("centerTimeout"),
        429 => bail!("rate"),
        401 if !discovery => bail!("expired"),
        200 => (),
        _ => bail!("centerOffline"),
    }
    read_payload(response).await
}

async fn read_payload(mut response: reqwest::Response) -> Result<Value> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(center_request_error)? {
        ensure!(body.len() + chunk.len() <= 8192, "invalid");
        body.extend_from_slice(&chunk);
    }
    let mut result: Value = serde_json::from_slice(&body).context("invalid")?;
    ensure!(result["code"] == 0 && result["data"].is_object(), "invalid");
    Ok(result["data"].take())
}

pub async fn options(raw: &str) -> Result<Value> {
    let origin = origin(raw)?;
    discover(&http(&origin, None)?, &origin).await
}

async fn discover(client: &Client, origin: &str) -> Result<Value> {
    let url = format!("{origin}/v1/oauth/options");
    let data = timeout(CENTER_REQUEST_TIMEOUT, async {
        let result = request(client.get(&url), true).await;
        // Discovery is read-only. Retry an interrupted request within the original deadline.
        match result {
            Err(error)
                if error
                    .downcast_ref::<reqwest::Error>()
                    .is_some_and(|cause| !cause.is_timeout()) =>
            {
                request(client.get(&url), true).await
            }
            result => result,
        }
    })
    .await
    .context("centerTimeout")??;
    Ok(PROVIDERS
        .into_iter()
        .map(|name| (name.to_owned(), Value::Bool(data[name] == true)))
        .collect())
}

fn is_key(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn valid_reply(value: &Value, provider: &str, field: &str) -> bool {
    value["provider"] == provider && value[field].as_str().is_some_and(is_key)
}

struct BrowserFlow {
    origin: String,
    verifier: String,
    challenge: String,
    listener: TcpListener,
}

impl BrowserFlow {
    async fn new(raw: &str) -> Result<Self> {
        let origin = origin(raw)?;
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes).map_err(|_| anyhow::anyhow!("invalid"))?;
        let verifier = hex::encode(bytes);
        let challenge = hex::encode(Sha256::digest(verifier.as_bytes()));
        Ok(Self {
            origin,
            verifier,
            challenge,
            listener,
        })
    }

    fn url(&self, provider: &str, device: Option<&str>) -> Result<String> {
        ensure!(PROVIDERS.contains(&provider), "invalid");
        let port = self.listener.local_addr()?.port();
        let mut url = format!(
            "{}/?login=desktop#provider={provider}&port={port}&challenge={}",
            self.origin, self.challenge
        );
        if let Some(id) = device {
            ensure!(is_key(id), "invalid");
            url.push_str(&format!("&link={id}"));
        }
        Ok(url)
    }

    async fn receive(&self, stream: &mut TcpStream) -> Result<String> {
        let mut buf = [0; 8192];
        let mut size = 0;
        while !buf[..size].windows(4).any(|w| w == b"\r\n\r\n") {
            let n = stream.read(&mut buf[size..]).await?;
            ensure!(n > 0, "invalid");
            size += n;
        }
        let mut lines = std::str::from_utf8(&buf[..size])?.lines();
        let ticket = lines
            .next()
            .and_then(|line| line.strip_prefix(&format!("GET /return/{}/", self.challenge)))
            .and_then(|line| line.strip_suffix(" HTTP/1.1"))
            .context("invalid")?;
        ensure!(
            is_key(ticket) || matches!(ticket, "failed" | "cancelled"),
            "invalid"
        );
        let mut hosts = lines.take_while(|l| !l.is_empty()).filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("host").then(|| value.trim())
        });
        let expected = self.listener.local_addr()?.to_string();
        ensure!(
            hosts.next() == Some(expected.as_str()) && hosts.next().is_none(),
            "invalid"
        );
        Ok(ticket.to_owned())
    }

    async fn wait(
        &self,
        desktop: Option<&DesktopHttp>,
        proxy: Option<&CenterProxy>,
        provider: &str,
        field: &str,
    ) -> Result<Value> {
        loop {
            let (mut socket, peer) = self.listener.accept().await?;
            if !peer.ip().is_loopback() {
                continue;
            }
            let Ok(Ok(ticket)) = timeout(Duration::from_secs(2), self.receive(&mut socket)).await
            else {
                continue;
            };
            let outcome = match ticket.as_str() {
                "cancelled" => Err(anyhow::anyhow!("cancelled")),
                "failed" => Err(anyhow::anyhow!("oauthFailed")),
                _ => {
                    let body = json!({"ticket":ticket,"verifier":self.verifier});
                    if let Some(client) = desktop {
                        client.collect(&self.origin, &body, provider, field).await
                    } else {
                        request(
                            http(&self.origin, proxy)?
                                .post(format!("{}/v1/oauth/desktop/collect", self.origin))
                                .header("Content-Type", "application/json")
                                .body(body.to_string()),
                            false,
                        )
                        .await
                    }
                }
            };
            let status = if outcome.is_ok() {
                "returned"
            } else {
                "stopped"
            };
            let response = format!(
                "HTTP/1.1 303 See Other\r\nLocation: {}/?login={status}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                self.origin
            );
            let _ = socket.write_all(response.as_bytes()).await;
            return outcome;
        }
    }
}

pub struct BrowserLink(String);

impl BrowserLink {
    pub fn open(&self) -> Result<()> {
        crate::update::launch_browser(&self.0)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

type LoginTask = tokio::task::JoinHandle<Result<Value>>;

struct PendingLogin {
    id: String,
    url: String,
    abort: tokio::task::AbortHandle,
    result: Option<LoginTask>,
}

impl Drop for PendingLogin {
    fn drop(&mut self) {
        self.abort.abort();
    }
}

#[derive(Default)]
pub struct BrowserLogin {
    active: Mutex<Option<PendingLogin>>,
    desktop: Option<Arc<DesktopHttp>>,
    proxy: Option<CenterProxy>,
}

impl BrowserLogin {
    pub fn desktop(dir: PathBuf) -> Self {
        Self {
            desktop: Some(Arc::new(DesktopHttp::new(dir))),
            ..Self::default()
        }
    }

    pub fn with_proxy(proxy: CenterProxy) -> Self {
        Self {
            proxy: Some(proxy),
            ..Self::default()
        }
    }

    pub async fn options(&self, raw: &str) -> Result<Value> {
        let origin = origin(raw)?;
        match &self.desktop {
            Some(client) => client.options(&origin).await,
            None => discover(&http(&origin, self.proxy.as_ref())?, &origin).await,
        }
    }

    pub fn cancel(&self, request_id: &str) {
        let mut active = self.active.lock().unwrap();
        if active.as_ref().is_some_and(|p| p.id == request_id) {
            active.take();
        }
    }

    // The UI can retry or copy only this request's native-generated URL.
    // The verifier never leaves the callback task.
    pub fn url(&self, id: &str) -> Result<BrowserLink> {
        let active = self.active.lock().unwrap();
        let pending = active
            .as_ref()
            .filter(|p| p.id == id && !p.abort.is_finished())
            .context("expired")?;
        Ok(BrowserLink(pending.url.clone()))
    }

    pub async fn begin(
        &self,
        id: &str,
        raw: &str,
        provider: &str,
        device: Option<&str>,
    ) -> Result<()> {
        ensure!(is_key(id), "invalid");
        let flow = BrowserFlow::new(raw).await?;
        let url = flow.url(provider, device)?;
        let mut active = self.active.lock().unwrap();
        ensure!(
            active.as_ref().is_none_or(|p| p.abort.is_finished()),
            "busy"
        );
        let provider = provider.to_owned();
        let field = if device.is_some() { "proof" } else { "token" };
        let desktop = self.desktop.clone();
        let proxy = self.proxy.clone();
        // Start accepting immediately, independent of opening the browser.
        // Bound the listener lifetime even if the webview is closed or reloaded.
        let task = tokio::spawn(async move {
            let value = timeout(
                Duration::from_secs(330),
                flow.wait(desktop.as_deref(), proxy.as_ref(), &provider, field),
            )
            .await
            .context("expired")??;
            // Desktop has already checked the reply before redirecting the browser.
            if desktop.is_none() {
                ensure!(valid_reply(&value, &provider, field), "invalid");
            }
            Ok(value)
        });
        *active = Some(PendingLogin {
            id: id.to_owned(),
            url,
            abort: task.abort_handle(),
            result: Some(task),
        });
        Ok(())
    }

    pub async fn wait(&self, id: &str) -> Result<Value> {
        let task = self
            .active
            .lock()
            .unwrap()
            .as_mut()
            .filter(|pending| pending.id == id)
            .and_then(|pending| pending.result.take())
            .context("cancelled")?;
        let result = task.await;
        self.cancel(id);
        result.context("cancelled")?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn retry_and_copy_reuse_only_the_pending_request() {
        let current = BrowserLogin::default();
        let first = "b".repeat(64);
        let second = "c".repeat(64);
        let device = "d".repeat(64);
        let center = "https://center.example:8443/";
        current
            .begin(&first, center, "linuxdo", None)
            .await
            .unwrap();
        let link = current.url(&first).unwrap();
        assert!(
            link.as_str()
                .starts_with("https://center.example:8443/?login=desktop#provider=linuxdo&")
        );
        assert!(!link.as_str().contains("link="));
        assert!(current.url(&second).is_err());
        assert!(
            current
                .begin(&second, center, "github", Some(&device))
                .await
                .is_err()
        );
        current.cancel(&second);
        assert_eq!(link.as_str(), current.url(&first).unwrap().as_str());
        current.cancel(&first);
        assert!(current.url(&first).is_err());
        assert!(current.wait(&first).await.is_err());
        current
            .begin(&second, center, "github", Some(&device))
            .await
            .unwrap();
        let retry = current.url(&second).unwrap();
        assert!(retry.as_str().ends_with(&format!("&link={device}")));
        current.cancel(&first);
        assert_eq!(retry.as_str(), current.url(&second).unwrap().as_str());
        let (cancelled, ()) =
            tokio::join!(current.wait(&second), async { current.cancel(&second) });
        assert_eq!(cancelled.unwrap_err().to_string(), "cancelled");
        assert!(current.url(&second).is_err());
    }

    #[tokio::test]
    async fn old_centers_rejecting_discovery_do_not_block_password_login() {
        for (status, discovery, expected_error) in [
            (404, true, None),
            (413, true, None),
            (413, false, Some("centerOffline")),
            (500, true, Some("centerOffline")),
            (504, true, Some("centerTimeout")),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut buf = [0; 4096];
                assert!(socket.read(&mut buf).await.unwrap() > 0);
                let header = format!(
                    "HTTP/1.1 {status} Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                socket.write_all(header.as_bytes()).await.unwrap();
            });
            let client = http(&format!("http://{addr}"), None).unwrap();
            let result = request(
                client.get(format!("http://{addr}/v1/oauth/options")),
                discovery,
            )
            .await;
            match expected_error {
                Some(code) => assert_eq!(result.unwrap_err().to_string(), code),
                None => assert_eq!(result.unwrap(), Value::Null),
            }
            server.await.unwrap();
        }
    }

    #[tokio::test]
    async fn discovery_retries_an_incomplete_response() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let body =
            r#"{"code":0,"data":{"linuxdo":true,"github":true,"google":true,"unknown":true}}"#;
        let server = tokio::spawn(async move {
            for content in [&body[..1], body] {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0; 4096];
                assert!(socket.read(&mut request).await.unwrap() > 0);
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{content}",
                    body.len()
                );
                socket.write_all(response.as_bytes()).await.unwrap();
                socket.shutdown().await.unwrap();
            }
        });
        let result = options(&format!("http://{addr}")).await.unwrap();
        assert_eq!(
            result,
            json!({"linuxdo": true, "github": true, "google": true})
        );
        server.await.unwrap();
    }

    // Manual integration check. Only navigates to a disposable localhost page.
    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "opens a temporary page in the default Windows browser"]
    async fn windows_browser_passes_the_full_authorization_fragment() {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut flow = BrowserFlow::new("https://center.example:8443/")
            .await
            .unwrap();
        flow.origin = format!("http://{}", server.local_addr().unwrap());
        let device = "a".repeat(64);
        let link = BrowserLink(flow.url("github", Some(&device)).unwrap());
        let fragment = link.as_str().split_once('#').unwrap().1.to_owned();
        // Fail closed if Windows or the browser truncates any part of this URL.
        let body = format!(
            r#"<!doctype html><meta charset="utf-8"><title>RuxHop</title>
            <link rel="icon" href="data:,"><script>
            if (location.hash.slice(1) === '{fragment}') {{
                const args=new URLSearchParams(location.hash.slice(1));
                location.replace('http://127.0.0.1:'+args.get('port')+'/return/'+args.get('challenge')+'/cancelled');
            }}
            </script>"#
        );
        let center = tokio::spawn(async move {
            let mut complete = false;
            while !complete {
                let (mut peer, _) = server.accept().await.unwrap();
                let mut buf = [0; 4096];
                let Ok(Ok(n)) = timeout(Duration::from_secs(1), peer.read(&mut buf)).await else {
                    continue;
                };
                if n == 0 {
                    continue;
                }
                complete = buf[..n].starts_with(b"GET /?login=stopped ");
                let page = if complete {
                    "<!doctype html><meta charset=utf-8><title>RuxHop</title><link rel='icon' href='data:,'><p>RuxHop ✓</p><script>window.close()</script>"
                } else {
                    &body
                };
                let msg = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{page}",
                    page.len()
                );
                peer.write_all(msg.as_bytes()).await.unwrap();
            }
        });
        tokio::task::spawn_blocking(move || link.open())
            .await
            .unwrap()
            .unwrap();
        let result = timeout(
            Duration::from_secs(20),
            flow.wait(None, None, "github", "token"),
        )
        .await
        .expect("no browser callback");
        assert_eq!(result.unwrap_err().to_string(), "cancelled");
        timeout(Duration::from_secs(6), center)
            .await
            .unwrap()
            .unwrap();
    }

    #[tokio::test]
    async fn desktop_url_has_no_secret_or_freeform_redirect() {
        for url in [
            "https://a:b@x",
            "https://x/other",
            "https://x/?x",
            "ftp://x",
            "file:///",
        ] {
            assert!(origin(url).is_err());
        }
        assert_eq!(
            origin("http://192.168.1.10:8000/").unwrap(),
            "http://192.168.1.10:8000"
        );
        let flow = BrowserFlow::new("https://center.example:8443/")
            .await
            .unwrap();
        let url = flow.url("github", None).unwrap();
        assert!(
            url.starts_with("https://center.example:8443/?login=desktop#provider=github&port=")
        );
        assert!(!url.contains(&flow.verifier));
        assert!(flow.url("github&url=other", None).is_err());
        let google = flow.url("google", None).unwrap();
        assert!(
            google.starts_with("https://center.example:8443/?login=desktop#provider=google&port=")
        );
        assert!(!google.contains(&flow.verifier));
        assert!(flow.url("google&link=other", None).is_err());
    }

    #[tokio::test]
    async fn loopback_checks_path_host_and_one_time_nonce() {
        let flow = BrowserFlow::new("https://center.example/").await.unwrap();
        let address = flow.listener.local_addr().unwrap();
        for (host, challenge, valid) in [
            ("wrong".to_string(), flow.challenge.clone(), false),
            (address.to_string(), "0".repeat(64), false),
            (address.to_string(), flow.challenge.clone(), true),
        ] {
            let mut sender = TcpStream::connect(address).await.unwrap();
            let mut socket = flow.listener.accept().await.unwrap().0;
            let msg = format!(
                "GET /return/{challenge}/{} HTTP/1.1\r\nHost: {host}\r\n\r\n",
                "a".repeat(64)
            );
            sender.write_all(msg.as_bytes()).await.unwrap();
            assert_eq!(flow.receive(&mut socket).await.is_ok(), valid);
        }
    }

    #[tokio::test]
    async fn failed_browser_authorization_is_reported_to_the_client() {
        let flow = BrowserFlow::new("https://center.example").await.unwrap();
        let address = flow.listener.local_addr().unwrap();
        let request = format!(
            "GET /return/{}/failed HTTP/1.1\r\nHost: {address}\r\n\r\n",
            flow.challenge
        );
        let (result, response) = timeout(Duration::from_secs(2), async {
            tokio::join!(flow.wait(None, None, "github", "token"), async {
                let mut browser = TcpStream::connect(address).await.unwrap();
                browser.write_all(request.as_bytes()).await.unwrap();
                let mut response = String::new();
                browser.read_to_string(&mut response).await.unwrap();
                response
            })
        })
        .await
        .unwrap();

        assert_eq!(result.unwrap_err().to_string(), "oauthFailed");
        assert!(response.contains("Location: https://center.example/?login=stopped\r\n"));
    }

    #[tokio::test]
    async fn browser_redirect_exchanges_ticket_only_with_original_verifier() {
        // Production requires HTTPS. Use a disposable loopback HTTP peer in this test.
        let mut flow = BrowserFlow::new("https://center.example").await.unwrap();
        let api = TcpListener::bind("127.0.0.1:0").await.unwrap();
        flow.origin = format!("http://{}", api.local_addr().unwrap());
        let expected = flow.verifier.clone();
        let server = tokio::spawn(async move {
            let (mut socket, _) = api.accept().await.unwrap();
            let mut buf = vec![0; 4096];
            let mut size = 0;
            loop {
                let n = socket.read(&mut buf[size..]).await.unwrap();
                assert!(n > 0);
                size += n;
                if buf[size - 1] == b'}' {
                    break;
                }
            }
            let content = std::str::from_utf8(&buf[..size]).unwrap();
            assert!(content.starts_with("POST /v1/oauth/desktop/collect HTTP/1.1"));
            let body: Value =
                serde_json::from_str(content.split_once("\r\n\r\n").unwrap().1).unwrap();
            assert_eq!(body["verifier"], expected);
            assert_eq!(body["ticket"], "c".repeat(64));
            let payload =
                json!({"code":0,"message":"","data":{"provider":"github","token":"e".repeat(64)}})
                    .to_string();
            socket
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        payload.len(),
                        payload
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        });
        let addr = flow.listener.local_addr().unwrap();
        let mut sender = TcpStream::connect(addr).await.unwrap();
        let msg = format!(
            "GET /return/{}/{} HTTP/1.1\r\nHost: {addr}\r\n\r\n",
            flow.challenge,
            "c".repeat(64)
        );
        sender.write_all(msg.as_bytes()).await.unwrap();
        let reply = timeout(
            Duration::from_secs(5),
            flow.wait(None, None, "github", "token"),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(reply["provider"], "github");
        let mut redirect = String::new();
        sender.read_to_string(&mut redirect).await.unwrap();
        assert!(redirect.contains("/?login=returned"));
        assert!(!redirect.contains(&flow.verifier));
        assert!(!redirect.contains(&"e".repeat(64)));
        server.await.unwrap();
    }
}
