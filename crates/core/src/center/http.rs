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

pub(super) const AUTHORIZATION_REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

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
struct CachedClient {
    generation: u64,
    entry: Option<(CenterRoute, Client)>,
}

#[derive(Default)]
struct Pool(Mutex<CachedClient>);

impl Pool {
    fn generation(&self) -> u64 {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).generation
    }

    async fn client(
        &self,
        origin: &str,
        proxy: Option<&CenterProxy>,
        session_request: bool,
        generation: u64,
    ) -> Result<Client> {
        // System proxy callbacks can enter the JVM or CFNetwork synchronously.
        // Keep them off both the runtime's I/O workers and the caller's JNI stack.
        let route = if let Some(proxy) = proxy {
            let proxy = proxy.clone();
            let origin = origin.to_owned();
            tokio::task::spawn_blocking(move || CenterRoute::new(&origin, Some(&proxy))).await?
        } else {
            CenterRoute::new(origin, None)
        };
        {
            let saved = self.0.lock().unwrap_or_else(|p| p.into_inner());
            if let Some((saved_route, client)) = saved.entry.as_ref()
                && *saved_route == route
            {
                return Ok(client.clone());
            }
        }
        // Platform TLS setup can block. A reset must never wait behind it.
        let (route, client) = tokio::task::spawn_blocking(move || {
            Self::build(&route, session_request).map(|client| (route, client))
        })
        .await??;
        let mut saved = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if saved.generation == generation {
            saved.entry = Some((route, client.clone()));
        }
        Ok(client)
    }

    fn build(route: &CenterRoute, session_request: bool) -> Result<Client> {
        // center_request applies the deadline for each operation, including response reads.
        let builder = route.builder()?.pool_idle_timeout(Duration::from_secs(30));
        #[cfg(test)]
        let builder = builder.no_proxy();
        let builder = if session_request {
            builder.retry(reqwest::retry::never())
        } else {
            builder
        };
        Ok(builder.build()?)
    }

    fn reset(&self, origin: &str, generation: Option<u64>) {
        let mut saved = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if generation.is_none_or(|g| g == saved.generation)
            && saved
                .entry
                .as_ref()
                .is_none_or(|(route, _)| route.origin == origin)
        {
            saved.generation = saved.generation.wrapping_add(1);
            saved.entry.take();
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

    pub(crate) fn reset_network(&self, origin: &str) {
        self.watch.reset(origin, None);
        self.roster.reset(origin, None);
        self.grants.reset(origin, None);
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
            "signout" => REMOVAL_REQUEST_TIMEOUT,
            "verify" | "verifyWatch" => REMOVAL_CHECK_TIMEOUT,
            "registrationStatus" => Duration::from_secs(2),
            _ => REQUEST_TIMEOUT,
        };
        let pool = self.http.pool(op);
        if op == "list" {
            // A user explicitly requested a new roster, possibly after a network change.
            pool.reset(url, None);
        }
        let generation = pool.generation();
        let result = tokio::time::timeout(budget, async {
            let client = pool
                .client(
                    url,
                    self.http.proxy.as_ref(),
                    matches!(op, "login" | "redeem" | "signout"),
                    generation,
                )
                .await?;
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
            pool.reset(url, Some(generation));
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
async fn slow_platform_proxy_does_not_freeze_timers_or_publish_a_late_client() {
    let pool = Pool::default();
    let proxy: CenterProxy = Arc::new(|_| {
        std::thread::sleep(Duration::from_millis(300));
        None
    });
    let generation = pool.generation();
    let pending = pool.client("https://center.invalid", Some(&proxy), false, generation);
    let result = tokio::time::timeout(Duration::from_millis(60), pending).await;
    assert!(
        result.is_err(),
        "a synchronous proxy callback stalled the timer"
    );
    let _ = pool
        .client("http://localhost", None, false, generation)
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(320)).await;
    let cached = pool.0.lock().unwrap();
    assert_eq!(cached.entry.as_ref().unwrap().0.origin, "http://localhost");
}

#[cfg(test)]
#[tokio::test]
async fn network_reset_also_forgets_grant_connections_and_ignores_late_errors() {
    let http = Http::default();
    let pool = http.pool("grant");
    let url = "http://127.0.0.1";
    let old = pool.generation();
    pool.client(url, None, false, old).await.unwrap();
    http.reset_network(url);
    assert!(pool.0.lock().unwrap().entry.is_none());
    pool.client(url, None, false, pool.generation())
        .await
        .unwrap();
    pool.reset(url, Some(old));
    assert!(pool.0.lock().unwrap().entry.is_some());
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
