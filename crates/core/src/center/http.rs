use super::{
    REQUEST_TIMEOUT, post, redeem,
    registration::PendingRegistration,
    signout::{REMOVAL_CHECK_TIMEOUT, REMOVAL_REQUEST_TIMEOUT},
};
use crate::{Engine, now};
use anyhow::{Context, Result};
use reqwest::{Client, ClientBuilder, Proxy, Url, redirect::Policy};
use serde_json::{Value, json};
use std::{
    io::Write,
    net::IpAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const AUTHORIZATION_REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

fn loopback_center(origin: &str) -> bool {
    Url::parse(origin).is_ok_and(|url| {
        url.host_str().is_some_and(|host| {
            host.trim_end_matches('.').eq_ignore_ascii_case("localhost")
                || host
                    .trim_matches(['[', ']'])
                    .parse::<IpAddr>()
                    .is_ok_and(|addr| addr.to_canonical().is_loopback())
        })
    })
}

/// Configure HTTP requests to the selected center origin.
pub fn center_client_builder(origin: &str) -> ClientBuilder {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let builder = Client::builder().redirect(Policy::none());
    if loopback_center(origin) {
        builder.no_proxy()
    } else {
        builder
    }
}

/// Resolve a system proxy for a center origin using the mobile host's network settings.
pub type CenterProxy = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

#[derive(PartialEq, Eq)]
pub struct CenterRoute {
    origin: String,
    proxy: Option<String>,
}

impl CenterRoute {
    pub fn new(origin: &str, resolve: Option<&CenterProxy>) -> Self {
        Self {
            origin: origin.to_owned(),
            proxy: resolve
                .filter(|_| !loopback_center(origin))
                .and_then(|f| f(origin)),
        }
    }

    pub fn builder(&self) -> Result<ClientBuilder> {
        let builder = center_client_builder(&self.origin);
        match &self.proxy {
            Some(proxy) => Ok(builder.proxy(Proxy::all(proxy)?)),
            None => Ok(builder),
        }
    }
}

#[derive(Default)]
struct Pool(Mutex<Option<(CenterRoute, Client)>>);

impl Pool {
    fn client(&self, route: CenterRoute, session_request: bool) -> Result<Client> {
        let mut saved = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((saved_route, client)) = saved.as_ref()
            && *saved_route == route
        {
            return Ok(client.clone());
        }
        // center_request applies the deadline for each operation, including response reads.
        let builder = route.builder()?.pool_idle_timeout(Duration::from_secs(30));
        #[cfg(test)]
        let builder = builder.no_proxy();
        let builder = if session_request {
            builder.retry(reqwest::retry::never())
        } else {
            builder
        };
        let client = builder.build()?;
        *saved = Some((route, client.clone()));
        Ok(client)
    }

    fn reset(&self, origin: &str) {
        let mut saved = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if saved
            .as_ref()
            .is_some_and(|(route, _)| route.origin == origin)
        {
            saved.take();
        }
    }
}

// A stuck HTTP/2 connection carrying a long poll must not stall interactive
// operations. Keep pooling within each workload, including consecutive grants.
#[derive(Default)]
pub(crate) struct Http {
    proxy: Option<CenterProxy>,
    watch: Pool,
    roster: Pool,
    grants: Pool,
    actions: Pool,
    session: Pool,
    verification: Pool,
    pub(super) pending_registration: Mutex<Option<PendingRegistration>>,
    pub(super) issuing: tokio::sync::Mutex<()>,
    diagnostics: AtomicBool,
}

impl Http {
    pub(crate) fn with_proxy(proxy: Option<CenterProxy>) -> Self {
        Self {
            proxy,
            ..Self::default()
        }
    }

    fn pool(&self, op: &str) -> &Pool {
        match op {
            "watch" | "verifyWatch" => &self.watch,
            "list" | "heartbeat" => &self.roster,
            "grant" => &self.grants,
            "login" | "redeem" | "signout" => &self.session,
            "verify" | "registrationStatus" => &self.verification,
            _ => &self.actions,
        }
    }
}

impl Engine {
    pub fn enable_center_diagnostics(&self) {
        self.http.diagnostics.store(true, Ordering::Relaxed);
    }

    // Only internal operation names, numeric codes and timings may enter this log.
    // Never include the endpoint, account, packet, response body or error chain.
    pub(super) fn record_center_time(&self, op: &'static str, started: Instant, outcome: &str) {
        if !self.http.diagnostics.load(Ordering::Relaxed) {
            return;
        }
        let elapsed = started.elapsed().as_millis();
        if outcome == "0" && (op == "watch" || (op == "heartbeat" && elapsed < 1000)) {
            return;
        }
        Self::write_center_timing(&self.dir, op, elapsed, outcome);
    }

    /// Share the desktop's bounded timing log with browser login, even before
    /// a device is registered. Pass only fixed labels, never request data.
    pub fn record_login_timing(
        dir: &std::path::Path,
        op: &'static str,
        started: Instant,
        outcome: &'static str,
    ) {
        Self::write_center_timing(dir, op, started.elapsed().as_millis(), outcome);
    }

    fn write_center_timing(dir: &std::path::Path, op: &str, elapsed: u128, outcome: &str) {
        let path = dir.join("center-timing.log");
        let line = format!("{} op={op} elapsed_ms={elapsed} result={outcome}", now());
        tokio::task::spawn_blocking(move || {
            static WRITER: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let _guard = WRITER.lock().unwrap_or_else(|e| e.into_inner());
            let mut options = std::fs::OpenOptions::new();
            options.create(true).write(true);
            if path.metadata().is_ok_and(|m| m.len() >= 64 * 1024) {
                options.truncate(true);
            } else {
                options.append(true);
            }
            if let Ok(mut file) = options.open(path) {
                let _ = writeln!(file, "{line}");
            }
        });
    }

    pub(crate) async fn center_request(
        &self,
        op: &'static str,
        url: &str,
        path: &str,
        payload: Value,
    ) -> Result<Value> {
        let started = Instant::now();
        let body = payload.to_string();
        let proof = self
            .ep()
            .secret_key()
            .sign(ruxhop_wire::center_message(path, &body).as_bytes());
        let packet = json!({"id":self.id(),"body":body,"signature":hex::encode(proof.to_bytes())});
        let endpoint = format!("{url}{path}");
        let budget = match op {
            "grant" => AUTHORIZATION_REQUEST_TIMEOUT,
            "heartbeat" => Duration::from_secs(3),
            "signout" => REMOVAL_REQUEST_TIMEOUT,
            "verify" | "verifyWatch" => REMOVAL_CHECK_TIMEOUT,
            "registrationStatus" => Duration::from_secs(2),
            _ => REQUEST_TIMEOUT,
        };
        let pool = self.http.pool(op);
        let result = tokio::time::timeout(budget, async {
            let route = CenterRoute::new(url, self.http.proxy.as_ref());
            let client = pool.client(route, matches!(op, "login" | "redeem" | "signout"))?;
            if op == "redeem" {
                redeem(&client, &endpoint, &packet).await
            } else {
                post(&client, &endpoint, &packet).await
            }
        })
        .await
        .context("centerTimeout")
        .and_then(|result| result);
        if result.is_err() {
            // A retry must get a new connection, without disturbing other pools.
            pool.reset(url);
        }
        let outcome = match &result {
            Ok(reply) => reply["code"].as_u64().unwrap_or(999).to_string(),
            Err(error) if error.to_string() == "gatewayTimeout" => "504".into(),
            Err(error) => super::request_error(error, op).into(),
        };
        self.record_center_time(op, started, &outcome);
        result
    }
}

#[cfg(test)]
#[test]
fn only_literal_loopback_centers_skip_proxy_selection() {
    let resolve: CenterProxy = Arc::new(|_| panic!("loopback must bypass the proxy selector"));
    for url in [
        "http://localhost:8096",
        "http://LOCALHOST.",
        "http://127.0.0.2",
        "http://[::1]",
        "http://[::ffff:127.0.0.1]",
    ] {
        assert!(loopback_center(url), "{url}");
        assert!(CenterRoute::new(url, Some(&resolve)).proxy.is_none());
    }
    for url in [
        "https://app.ruxhop.com",
        "http://192.168.1.5:8096",
        "https://localhost.example",
    ] {
        assert!(!loopback_center(url), "{url}");
    }
}

#[cfg(test)]
#[tokio::test]
async fn selected_system_route_connects_to_the_proxy() {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        time::timeout,
    };

    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    let resolve: CenterProxy = Arc::new(move |_| Some(format!("http://{address}")));
    let origin = "http://center.test.invalid";
    let proxy = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            request.push(socket.read_u8().await.unwrap());
        }
        assert!(request.starts_with(b"GET http://center.test.invalid/probe HTTP/1.1\r\n"));
        socket
            .write_all(b"HTTP/1.1 204 No Content\r\n\r\n")
            .await
            .unwrap();
    });
    let client = CenterRoute::new(origin, Some(&resolve))
        .builder()
        .unwrap()
        .build()
        .unwrap();
    let response = timeout(
        Duration::from_secs(3),
        client.get(format!("{origin}/probe")).send(),
    )
    .await;
    assert_eq!(response.unwrap().unwrap().status().as_u16(), 204);
    proxy.await.unwrap();
}
