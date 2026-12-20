use super::*;
use crate::oauth::{BrowserFlow, BrowserLogin};
use reqwest::Url;
use serde_json::json;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    time::{sleep, timeout},
};

async fn center() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    (listener, origin)
}

async fn read_request(socket: &mut TcpStream, path: &str) {
    let mut reader = BufReader::new(socket);
    let mut line = String::new();
    reader.read_line(&mut line).await.unwrap();
    assert!(
        line.starts_with(path),
        "expected {path}, received {} bytes",
        line.len()
    );
    let mut size = 0;
    loop {
        line.clear();
        assert!(reader.read_line(&mut line).await.unwrap() > 0);
        if line == "\r\n" {
            break;
        }
        if let Some((key, value)) = line.split_once(':')
            && key.eq_ignore_ascii_case("content-length")
        {
            size = value.trim().parse::<usize>().unwrap();
        }
    }
    if path.starts_with("POST") {
        assert!((1..8192).contains(&size));
        reader.read_exact(&mut vec![0; size]).await.unwrap();
    }
}

fn ok(data: Value) -> String {
    let body = json!({"code":0,"data":data}).to_string();
    format!(
        "HTTP/1.1 200 OK\r\nConnection: keep-alive\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

async fn timings(http: &DesktopHttp, count: usize) -> String {
    let path = http.dir.join("center-timing.log");
    timeout(Duration::from_secs(2), async {
        loop {
            let lines = std::fs::read_to_string(&path).unwrap_or_default();
            if lines.lines().count() >= count && lines.ends_with('\n') {
                return lines;
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("missing desktop login timings")
}

fn prime(http: &DesktopHttp, origin: &str, client: Client) {
    *http.warm.lock().unwrap() = Some(WarmClient {
        origin: origin.to_string(),
        verified: Instant::now(),
        client,
    });
}

const POST: &str = "POST /v1/oauth/desktop/collect HTTP/1.1";

#[tokio::test]
async fn options_and_collection_share_a_socket_without_logging_request_data() {
    discovery_then_collect(false).await;
}

#[tokio::test]
async fn center_closing_discovery_socket_still_receives_only_one_post() {
    discovery_then_collect(true).await;
}

#[tokio::test]
async fn desktop_can_sign_out_and_complete_a_second_browser_login() {
    let root = tempfile::tempdir().unwrap();
    let engine = Engine::open(
        ruxhop_core::new_secret(),
        root.path().to_owned(),
        root.path().join("files"),
        false,
    )
    .await
    .unwrap();
    let login = BrowserLogin::desktop(root.path().to_owned());
    let (server, origin) = center().await;
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
    let serve = async {
        for enrollment in 1..=2 {
            let mut auth = server.accept().await.unwrap().0;
            read_request(&mut auth, "GET /v1/oauth/options HTTP/1.1").await;
            auth.write_all(ok(json!({"github":true})).as_bytes())
                .await
                .unwrap();
            read_request(&mut auth, POST).await;
            let grant = ok(json!({"provider":"github", "token":format!("{enrollment:064x}")}));
            auth.write_all(grant.as_bytes()).await.unwrap();

            let mut session = server.accept().await.unwrap().0;
            read_request(&mut session, "POST /v1/auth/redeem HTTP/1.1").await;
            let directory = ok(json!({
                "account":format!("account-{enrollment}"),
                "registration":format!("{enrollment:032x}"), "login_provider":"github",
                "expires":now+600,
                "members":[{"id":engine.id(),"kind":"desktop","name":"Test","last":now,"until":0}]
            }));
            session.write_all(directory.as_bytes()).await.unwrap();
            if enrollment == 1 {
                read_request(&mut session, "POST /v1/device/remove HTTP/1.1").await;
                session.write_all(ok(json!({})).as_bytes()).await.unwrap();
            }
        }
    };
    let desktop = async {
        for enrollment in 1..=2 {
            assert_eq!(login.options(&origin).await.unwrap()["github"], true);
            let request = format!("{enrollment:064x}");
            login
                .begin(&request, &origin, "github", None)
                .await
                .unwrap();
            let url = Url::parse(login.url(&request).unwrap().as_str()).unwrap();
            let query: std::collections::HashMap<_, _> = url
                .fragment()
                .unwrap()
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .collect();
            let addr = format!("127.0.0.1:{}", query["port"]);
            let mut browser = TcpStream::connect(&addr).await.unwrap();
            let handoff = format!(
                "GET /return/{}/{} HTTP/1.1\r\nHost: {addr}\r\n\r\n",
                query["challenge"],
                "a".repeat(64)
            );
            browser.write_all(handoff.as_bytes()).await.unwrap();
            let grant = login.wait(&request).await.unwrap();
            let mut redirect = String::new();
            browser.read_to_string(&mut redirect).await.unwrap();
            assert!(redirect.contains("/?login=returned\r\n"));
            engine
                .directory_action(json!({
                    "op":"redeem", "url":origin, "token":grant["token"], "name":"Test"
                }))
                .await
                .unwrap();
            assert_eq!(
                engine.view()["center"]["account"],
                format!("account-{enrollment}")
            );
            if enrollment == 1 {
                engine.sign_out(false, || {}).await.unwrap();
                assert!(engine.view()["center"].is_null());
            }
        }
    };
    timeout(Duration::from_secs(5), async {
        tokio::join!(desktop, serve)
    })
    .await
    .expect("the desktop should complete both browser sign-ins around a sign-out");
    engine.close().await;
}

async fn discovery_then_collect(close: bool) {
    let dir = tempfile::tempdir().unwrap();
    let http = DesktopHttp::new(dir.path().to_owned());
    let (server, origin) = center().await;
    let body = json!({"ticket":"c".repeat(64), "verifier":"d".repeat(64)});
    let serve = async {
        let mut socket = server.accept().await.unwrap().0;
        read_request(&mut socket, "GET /v1/oauth/options HTTP/1.1").await;
        let options = ok(json!({"google":true}));
        if close {
            socket
                .write_all(options.replace("keep-alive", "close").as_bytes())
                .await
                .unwrap();
            socket.shutdown().await.unwrap();
            socket = server.accept().await.unwrap().0;
        } else {
            socket.write_all(options.as_bytes()).await.unwrap();
        }
        read_request(&mut socket, POST).await;
        let response = ok(json!({"provider":"google","token":"a".repeat(64)}));
        socket.write_all(response.as_bytes()).await.unwrap();
    };
    let login = async {
        assert!(http.options(&origin).await.unwrap()["google"] == true);
        assert!(
            http.collect(&origin, &body, "google", "token")
                .await
                .is_ok()
        );
    };
    timeout(Duration::from_secs(3), async { tokio::join!(login, serve) })
        .await
        .expect("unexpected number of connections for discovery and collection");
    let log = timings(&http, 2).await;
    assert_eq!(log.lines().count(), 2);
    assert!(log.contains("op=oauthoptions ") && log.contains("op=oauthcollect "));
    for line in log.lines() {
        let parts: Vec<_> = line.split_whitespace().collect();
        assert_eq!(parts.len(), 4);
        assert!(parts[0].parse::<u64>().is_ok());
        assert!(matches!(parts[1], "op=oauthoptions" | "op=oauthcollect"));
        assert!(
            parts[2]
                .strip_prefix("elapsed_ms=")
                .unwrap()
                .parse::<u64>()
                .is_ok()
        );
        assert_eq!(parts[3], "result=0");
    }
}

#[tokio::test]
async fn only_a_failed_connection_can_retry_with_a_fresh_client() {
    let dir = tempfile::tempdir().unwrap();
    let http = DesktopHttp::new(dir.path().to_owned());
    let (server, origin) = center().await;
    // A loopback proxy on port zero cannot accept a connection. Only the
    // fresh client can reach the simulated center.
    let unavailable = client_builder(&origin)
        .proxy(reqwest::Proxy::http("http://127.0.0.1:0").unwrap())
        .connect_timeout(Duration::from_millis(300))
        .retry(reqwest::retry::never())
        .build()
        .unwrap();
    prime(&http, &origin, unavailable);
    let serve = async {
        let mut socket = server.accept().await.unwrap().0;
        read_request(&mut socket, POST).await;
        let response = ok(json!({"provider":"github","proof":"e".repeat(64)}));
        socket.write_all(response.as_bytes()).await.unwrap();
    };
    let body = json!({});
    let (result, ()) = timeout(Duration::from_secs(3), async {
        tokio::join!(http.collect(&origin, &body, "github", "proof"), serve)
    })
    .await
    .unwrap();
    assert!(result.is_ok());
    let log = timings(&http, 2).await;
    assert_eq!(log.lines().count(), 2);
    assert!(
        log.lines()
            .any(|l| l.contains("op=oauthcollect ") && l.ends_with("result=connectFailed"))
    );
    assert!(
        log.lines()
            .any(|l| l.contains("op=oauthretry ") && l.ends_with("result=0"))
    );
}

#[tokio::test]
async fn connection_failures_stop_after_one_retry() {
    let dir = tempfile::tempdir().unwrap();
    let http = DesktopHttp::new(dir.path().to_owned());
    // Port zero cannot be a listening TCP endpoint.
    let result = http
        .collect("http://127.0.0.1:0", &json!({}), "google", "token")
        .await;
    assert_eq!(Engine::public_error(&result.err().unwrap()), "oauthConnect");
    let log = timings(&http, 2).await;
    assert_eq!(log.matches("op=oauthcollect ").count(), 1);
    assert_eq!(log.matches("op=oauthretry ").count(), 1);
    assert_eq!(log.matches("result=connectFailed").count(), 2);
}

// Use a real loopback callback, while the simulated center accepts only one
// POST. An attempted replay would block or leave a pending second connection.
async fn callback(reply: &str, expected_error: Option<&str>, diagnostic: &str) {
    let dir = tempfile::tempdir().unwrap();
    let http = DesktopHttp::new(dir.path().to_owned());
    let (server, origin) = center().await;
    let flow = BrowserFlow::new(&origin).await.unwrap();
    let browser = async {
        let addr = flow.listener.local_addr().unwrap();
        let mut stream = TcpStream::connect(addr).await.unwrap();
        let path = format!(
            "GET /return/{}/{} HTTP/1.1\r\nHost: {addr}\r\n\r\n",
            flow.challenge,
            "c".repeat(64)
        );
        stream.write_all(path.as_bytes()).await.unwrap();
        let mut redirect = String::new();
        stream.read_to_string(&mut redirect).await.unwrap();
        redirect
    };
    let serve = async {
        let mut socket = server.accept().await.unwrap().0;
        read_request(&mut socket, POST).await;
        socket.write_all(reply.as_bytes()).await.unwrap();
        socket.shutdown().await.unwrap();
    };
    let (result, redirect, ()) = timeout(Duration::from_secs(3), async {
        tokio::join!(flow.wait(Some(&http), None, "google", "token"), browser, serve)
    })
    .await
    .expect("desktop login did not finish after the first response");
    let status = match expected_error {
        Some(code) => {
            let Err(error) = result else {
                panic!("unexpected success");
            };
            assert_eq!(Engine::public_error(&error), code);
            "stopped"
        }
        None => {
            assert!(result.is_ok());
            "returned"
        }
    };
    assert!(redirect.contains(&format!("Location: {origin}/?login={status}\r\n")));
    assert!(!redirect.contains(&flow.verifier));
    assert!(
        timeout(Duration::from_millis(20), server.accept())
            .await
            .is_err()
    );
    let log = timings(&http, 1).await;
    assert_eq!(log.lines().count(), 1);
    assert!(log.contains("op=oauthcollect "));
    assert!(log.trim().ends_with(&format!("result={diagnostic}")));
}

#[tokio::test]
async fn gateway_and_http_errors_never_replay_a_ticket() {
    for (status, code) in [
        ("504", "oauthGatewayTimeout"),
        ("408", "oauthCollectTimeout"),
        ("401", "expired"),
        ("429", "rate"),
    ] {
        let reply = format!("HTTP/1.1 {status} Error\r\nContent-Length: 0\r\n\r\n");
        callback(&reply, Some(code), status).await;
    }
}

#[tokio::test]
async fn interrupted_and_invalid_results_never_report_success_or_retry() {
    for reply in [
        String::new(),
        "HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n{".to_string(),
        ok(json!({"provider":"github","token":"e".repeat(64)})),
        ok(json!({"provider":"google","proof":"e".repeat(64)})),
        ok(json!({"provider":"google","token":"malformed"})),
    ] {
        callback(&reply, Some("oauthIncomplete"), "incomplete").await;
    }
    let good = ok(json!({"provider":"google","token":"e".repeat(64)}));
    callback(&good, None, "0").await;
}

#[tokio::test]
async fn timeout_after_post_does_not_retry_even_if_the_body_never_arrives() {
    for initial in ["", "HTTP/1.1 200 OK\r\nContent-Length: 33\r\n\r\n{"] {
        let dir = tempfile::tempdir().unwrap();
        let http = DesktopHttp::new(dir.path().to_owned());
        let (server, origin) = center().await;
        let short = client_builder(&origin)
            .timeout(Duration::from_millis(250))
            .retry(reqwest::retry::never())
            .build()
            .unwrap();
        prime(&http, &origin, short);
        let serve = async {
            let mut socket = server.accept().await.unwrap().0;
            read_request(&mut socket, POST).await;
            socket.write_all(initial.as_bytes()).await.unwrap();
            socket // Hold the connection open until the client times out.
        };
        let body = json!({});
        let (result, _socket) = timeout(Duration::from_secs(3), async {
            tokio::join!(http.collect(&origin, &body, "google", "token"), serve)
        })
        .await
        .unwrap();
        assert_eq!(
            Engine::public_error(&result.err().unwrap()),
            "oauthCollectTimeout"
        );
        let log = timings(&http, 1).await;
        assert!(log.trim().ends_with("result=timeout"));
        assert!(!log.contains("op=oauthretry "));
    }
}
