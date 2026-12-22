use super::*;
mod resume;
mod session;
use ruxhop_wire::{ALPN, Reply, Request, read, write};
use std::{fs, path::Path};
use tempfile::TempDir;
use tokio::time::{Duration, sleep, timeout};

async fn app(dir: &Path, key: [u8; 32]) -> Arc<Engine> {
    Engine::open(key, dir.join("data"), dir.join("inbox"), false)
        .await
        .unwrap()
}
fn local(a: &Arc<Engine>, b: &Arc<Engine>) {
    for (x, y) in [(a, b), (b, a)] {
        x.hints.lock().unwrap().insert(
            y.id(),
            (SocketAddr::from(([127, 0, 0, 1], y.port())), now()),
        );
    }
}
async fn wait(a: &Engine, check: impl Fn(&Value) -> bool) -> Value {
    timeout(Duration::from_secs(8), async {
        loop {
            let s = a.view();
            if check(&s) {
                return s;
            }
            sleep(Duration::from_millis(30)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("state timeout: {}", a.view()))
}
async fn pair(a: &Arc<Engine>, b: &Arc<Engine>, name: &str) -> String {
    local(a, b);
    a.invite().unwrap();
    let t = a.view()["invite"]["ticket"].as_str().unwrap().to_owned();
    b.begin_join(&t, name, "phone").unwrap();
    let req = wait(a, |s| s["requests"][0]["type"] == "join").await;
    assert_eq!(req["requests"][0]["code"], b.view()["joining"]);
    a.answer(req["requests"][0]["id"].as_str().unwrap(), true)
        .unwrap();
    wait(b, |s| {
        s["devices"]
            .as_array()
            .is_some_and(|list| list.iter().any(|d| d["id"] == a.id()))
    })
    .await;
    assert!(a.view()["invite"].is_null());
    t
}
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn directory_survives_outage_then_fails_closed() {
    let root = TempDir::new().unwrap();
    let c_key = new_secret();
    let c_dir = root.path().join("c");
    let c = app(&c_dir, c_key).await;
    let d = app(&root.path().join("d"), new_secret()).await;
    c.create("legacy", "desktop").unwrap();
    let old = c.lock().disk.group.clone().unwrap();
    let registration = state::token();
    let account = json!({
    "account":"test", "url":"http://127.0.0.1:0",
    "registration":registration,"expires":now()+100,
    "members":[
       {"id":c.id(),"name":"C","kind":"desktop","last":now(),"until":0},
       {"id":d.id(),"name":"D","kind":"desktop","last":now(),"until":0}
    ]});
    for client in [&c, &d] {
        client
            .update_directory(serde_json::from_value(account.clone()).unwrap())
            .unwrap();
    }
    c.close().await;
    let c = app(&c_dir, c_key).await;
    local(&c, &d);
    assert!(c.directory_action(json!({"op":"list"})).await.is_err());
    assert_eq!(c.view()["center"]["disconnected"], true);
    assert!(c.apply_group(old).is_err());
    assert_eq!(c.view()["me"], "C");
    let path = root.path().join("sample.bin");
    fs::write(&path, b"offline roster").unwrap();
    d.preference(&c.id(), "C", true).unwrap();
    c.send(&d.id(), &path, "sample.bin").await.unwrap();
    assert_eq!(
        fs::read(d.inbox.join("sample.bin")).unwrap(),
        b"offline roster"
    );
    c.invite().unwrap();
    let mut pinned = account.clone();
    pinned["url"] = json!("https://center.example");
    pinned["relay"] = json!("same-origin");
    c.update_directory(serde_json::from_value(pinned).unwrap())
        .unwrap();
    assert!(c.view()["invite"].is_null());
    assert!(c.invite().is_err());
    c.lock().disk.center.as_mut().unwrap().expires = now();
    assert!(c.send(&d.id(), &path, "expired.bin").await.is_err());
    assert!(c.invite().is_err());
    c.block_directory();
    assert!(c.view()["devices"].as_array().unwrap().is_empty());
    c.leave_directory().unwrap();
    assert_eq!(c.view()["me"], "legacy");
    assert_eq!(c.view()["recent"][0]["name"], "sample.bin");
    c.close().await;
    d.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn encrypted_roundtrip_decline_resume_collision_and_restart() {
    let root = TempDir::new().unwrap();
    let dir = root.path();
    let bkey = new_secret();
    let a = app(&dir.join("a"), new_secret()).await;
    let b = app(&dir.join("b"), bkey).await;
    a.create("Home", "desktop").unwrap();
    pair(&a, &b, "Phone").await;
    b.set_auto_all(false).unwrap();
    let data: Vec<_> = (0..1_500_023).map(|n| (n % 233) as u8).collect();
    let src = dir.join("海边.jpg");
    fs::write(&src, &data).unwrap();
    let bid = b.id();
    let offer = async {
        let attempt = a.send(&bid, &src, "photo.jpg").await;
        assert_eq!(
            attempt.as_ref().err().map(ToString::to_string).as_deref(),
            Some("denied"),
            "send: {attempt:?}"
        );
        assert_eq!(
            Engine::public_error(attempt.as_ref().unwrap_err()),
            "declined"
        );
        attempt
    };
    let reject = async {
        let s = wait(&b, |s| s["requests"][0]["type"] == "offer").await;
        b.answer(s["requests"][0]["id"].as_str().unwrap(), false)
            .unwrap();
    };
    let (result, _) = tokio::join!(offer, reject);
    assert!(result.is_err());
    assert!(!b.inbox.join("photo.jpg").exists());
    b.preference(&a.id(), "Desk", true).unwrap();
    fs::write(b.inbox.join("photo.jpg"), "existing").unwrap();
    use sha2::{Digest, Sha256};
    let digest = hex::encode(Sha256::digest(&data));
    let key = hex::encode(Sha256::digest(format!("{}:{digest}:photo.jpg", a.id())));
    let part = b.inbox.join(format!(".ruxhop-{key}.part"));
    fs::write(&part, &data[..400_007]).unwrap();
    a.send(&b.id(), &src, "photo.jpg").await.unwrap();
    let state = wait(&a, |state| state["devices"][0]["route"].is_string()).await;
    let direct = &state["devices"][0];
    assert_eq!(direct["route"], "lan");
    assert_eq!(direct["link"]["label"], "lan");
    assert!(direct["link"]["directTx"].as_u64().unwrap() > 0);
    assert_eq!(direct["link"]["relayTx"], 0);
    assert_eq!(fs::read(b.inbox.join("photo (1).jpg")).unwrap(), data);
    assert_eq!(fs::read(b.inbox.join("photo.jpg")).unwrap(), b"existing");
    assert!(!part.exists());
    let received_id = b.view()["recent"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        b.history_path(&received_id),
        Some(b.inbox.join("photo (1).jpg"))
    );
    let sent_id = a.view()["recent"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(a.history_path(&sent_id), Some(src.clone()));
    a.action(json!({"op":"removeHistory","id":sent_id}))
        .unwrap();
    assert!(
        !a.view()["recent"]
            .as_array()
            .unwrap()
            .iter()
            .any(|j| j["id"] == sent_id)
    );
    let old = b.id();
    b.close().await;
    drop(b);
    let b = app(&dir.join("b"), bkey).await;
    local(&a, &b);
    assert_eq!(old, b.id());
    assert_eq!(b.view()["devices"][0]["name"], "Desk");
    assert_eq!(b.view()["devices"][0]["auto"], true);
    a.preference(&b.id(), "Mobile", true).unwrap();
    fs::write(&src, b"").unwrap();
    b.send(&a.id(), &src, "empty.bin").await.unwrap();
    assert_eq!(
        fs::read(a.inbox.join("empty.bin")).unwrap(),
        Vec::<u8>::new()
    );
    b.close().await;
    a.close().await;
}
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn group_sync_unsigned_injection_expiry_replay_and_revocation() {
    let root = TempDir::new().unwrap();
    let a = app(&root.path().join("a"), new_secret()).await;
    let b = app(&root.path().join("b"), new_secret()).await;
    let c = app(&root.path().join("c"), new_secret()).await;
    a.create("owner", "desktop").unwrap();
    let t = pair(&a, &b, "B").await;
    local(&a, &c);
    local(&b, &c);
    // Peer-to-peer local pairing: both sides own their own local peer list.
    assert_eq!(a.view()["owner"], a.id());
    assert_eq!(b.view()["owner"], b.id());
    // Replaying a consumed ticket is denied.
    c.begin_join(&t, "C", "desktop").unwrap();
    wait(&c, |s| s["error"] == "denied").await;
    // Expired ticket is denied.
    a.invite().unwrap();
    a.lock().invite.as_mut().unwrap().until = now() - 1;
    let t = a.lock().invite.as_ref().unwrap().ticket.encode().unwrap();
    c.begin_join(&t, "C", "desktop").unwrap();
    wait(&c, |s| s["error"] == "denied").await;
    let denied = |c: Arc<Engine>, a: Arc<Engine>| async move {
        let dest = iroh::EndpointAddr::new(a.ep().id())
            .with_ip_addr(SocketAddr::from(([127, 0, 0, 1], a.port())));
        let conn = c.ep().connect(dest, ALPN).await.unwrap();
        let (mut tx, mut rx) = conn.open_bi().await.unwrap();
        write(&mut tx, &Request::Sync { group: None })
            .await
            .unwrap();
        assert!(matches!(
            read::<Reply>(&mut rx).await.unwrap(),
            Reply::Denied { .. }
        ));
    };
    denied(c.clone(), a.clone()).await;
    // Previously invited peer B can invite C directly without needing A's permission.
    pair(&b, &c, "C").await;
    assert_eq!(b.view()["devices"].as_array().unwrap().len(), 2);
    assert_eq!(a.view()["devices"].as_array().unwrap().len(), 1);
    assert_eq!(c.view()["devices"].as_array().unwrap().len(), 1);
    // Forged unsigned group injection is still rejected.
    let g = a.lock().disk.group.clone().unwrap();
    let mut fake = g.clone();
    fake.version += 50;
    assert!(b.apply_group(fake).is_err());
    // Revoking B on A removes only A from B on next sync, leaving B<->C intact.
    a.revoke(&b.id()).unwrap();
    denied(b.clone(), a.clone()).await;
    b.wake.notify_one();
    wait(&b, |s| {
        s["devices"]
            .as_array()
            .is_some_and(|list| list.len() == 1 && list[0]["id"] == c.id())
    })
    .await;
    assert_eq!(b.view()["revoked"], false);
    // B can also independently revoke C.
    b.revoke(&c.id()).unwrap();
    denied(c.clone(), b.clone()).await;
    c.wake.notify_one();
    wait(&c, |s| s["devices"].as_array().unwrap().is_empty()).await;
    assert_eq!(c.view()["revoked"], false);
    a.close().await;
    b.close().await;
    c.close().await;
}
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn relay_only_invite_and_transfer() {
    use iroh::{EndpointAddr, RelayMode, address_lookup::memory::MemoryLookup, tls::CaTlsConfig};
    let (map, url, _server) = iroh::test_utils::run_relay_server_with(false)
        .await
        .unwrap();
    let root = TempDir::new().unwrap();
    let lookup = MemoryLookup::new();
    let mut peers = vec![];
    for n in ["sender", "receiver"] {
        // Self-signed loopback test relay only. QUIC endpoint keys are still verified.
        let ep = Endpoint::builder(presets::N0)
            .clear_address_lookup()
            .address_lookup(lookup.clone())
            .clear_ip_transports()
            .relay_mode(RelayMode::Custom(map.clone()))
            .alpns(vec![ALPN.to_vec()])
            .ca_tls_config(CaTlsConfig::insecure_skip_verify())
            .bind()
            .await
            .unwrap();
        timeout(Duration::from_secs(10), ep.online()).await.unwrap();
        lookup.add_endpoint_info(EndpointAddr::new(ep.id()).with_relay_url(url.clone()));
        let dir = root.path().join(n);
        let inbox = dir.join("files");
        fs::create_dir_all(&inbox).unwrap();
        let this = Arc::new(Engine {
            options: EngineOptions::default(),
            transport: tokio::sync::watch::channel(Transport {
                ep,
                port: 0,
                relay: None,
            })
            .0,
            dir,
            inbox,
            internet: true,
            data: Mutex::new(State::default()),
            wake: Notify::new(),
            rediscover: tokio::sync::watch::channel(0).0,
            hash_slots: Semaphore::new(2),
            directory_wake: Notify::new(),
            directory_updates: tokio::sync::watch::channel(()).0,
            heartbeat_cancel: tokio::sync::watch::channel(0).0,
            management: Default::default(),
            http: Default::default(),
            limit: Arc::new(Semaphore::new(10)),
            hints: Mutex::new(HashMap::new()),
            #[cfg(not(target_os = "ios"))]
            bonjour: Default::default(),
            conns: Mutex::new(HashMap::new()),
            clipboard_tx: tokio::sync::broadcast::channel(32).0,
            incoming_tx: tokio::sync::broadcast::channel(512).0,
        });
        this.start();
        peers.push(this)
    }
    let (a, b) = (&peers[0], &peers[1]);
    a.create("A", "desktop").unwrap();
    a.invite().unwrap();
    b.begin_join(a.view()["invite"]["ticket"].as_str().unwrap(), "B", "phone")
        .unwrap();
    let req = wait(a, |s| s["requests"][0]["type"] == "join").await;
    a.answer(req["requests"][0]["id"].as_str().unwrap(), true)
        .unwrap();
    wait(b, |s| s["me"] == "B").await;
    b.preference(&a.id(), "A", true).unwrap();
    let f = root.path().join("test.txt");
    let data = "relay-only-data".repeat(7000);
    fs::write(&f, &data).unwrap();
    a.send(&b.id(), &f, "test.txt").await.unwrap();
    let state = a.view();
    let device = &state["devices"][0];
    assert_eq!(device["route"], "relay");
    assert_eq!(device["online"], true);
    assert!(device["link"]["relayTx"].as_u64().unwrap() > 0);
    assert!(device["link"]["relay"].is_string());
    assert_eq!(device["link"]["directTx"], 0);
    assert_eq!(fs::read_to_string(b.inbox.join("test.txt")).unwrap(), data);
    a.close().await;
    b.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn browser_approval_does_not_publish_the_roster_or_survive_expiry() {
    let dir = TempDir::new().unwrap();
    let a = app(&dir.path().join("a"), new_secret()).await;
    let browser = app(&dir.path().join("guest"), new_secret()).await;
    local(&browser, &a);
    a.create("A", "desktop").unwrap();
    a.invite().unwrap();
    let ticket = a.lock().invite.as_ref().unwrap().ticket.clone();
    let c = browser.connect(&a.id(), &[]).await.unwrap();
    let (mut tx, mut rx) = c.open_bi().await.unwrap();
    let member = browser.describe("Guest", "web").unwrap();
    write(
        &mut tx,
        &Request::Join {
            nonce: ticket.nonce,
            member,
        },
    )
    .await
    .unwrap();
    tx.finish().unwrap();
    let rq = wait(&a, |s| s["requests"][0]["kind"] == "web").await;
    a.answer(rq["requests"][0]["id"].as_str().unwrap(), true)
        .unwrap();
    assert!(matches!(
        read::<Reply>(&mut rx).await.unwrap(),
        Reply::Guest { .. }
    ));
    assert_eq!(a.view()["devices"].as_array().unwrap().len(), 1);
    assert_eq!(
        state::Disk::load(&a.dir)
            .unwrap()
            .group
            .unwrap()
            .members
            .len(),
        1
    );
    assert!(a.preference(&browser.id(), "not allowed", true).is_err());
    let ping = || async {
        let c = browser.connect(&a.id(), &[]).await.unwrap();
        let (mut tx, mut rx) = c.open_bi().await.unwrap();
        write(&mut tx, &Request::Sync { group: None })
            .await
            .unwrap();
        read::<Reply>(&mut rx).await.unwrap()
    };
    assert!(matches!(ping().await, Reply::Pong));
    a.lock().guests.get_mut(&browser.id()).unwrap().1 = now() - 1;
    assert!(matches!(ping().await, Reply::Denied { .. }));
    a.close().await;
    browser.close().await;
}
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn lan_locator_requires_matching_channel_confirmation() {
    let dir = TempDir::new().unwrap();
    let a = app(&dir.path().join("owner"), new_secret()).await;
    let b = app(&dir.path().join("member"), new_secret()).await;
    a.create("Admin", "desktop").unwrap();
    a.invite().unwrap();
    let locator = a.view()["invite"]["code"].as_str().unwrap().to_owned();
    assert_eq!(locator.len(), 9);
    // Model a delivered multicast packet, and use real QUIC for the full exchange.
    local(&a, &b);
    b.hints.lock().unwrap().insert(
        format!("{locator}:{}", a.id()),
        (SocketAddr::from(([127, 0, 0, 1], a.port())), now()),
    );
    let typed = format!("{} {} {}", &locator[..3], &locator[3..6], &locator[6..]);
    let result = b
        .connection_action(json!({
            "op": "connect", "code": typed, "name": "Work", "kind": "desktop",
        }))
        .await
        .unwrap();
    assert_eq!(result["local"], true);
    let inbound = wait(&a, |state| state["requests"][0]["type"] == "join").await;
    let local_code = inbound["requests"][0]["code"].clone();
    assert_eq!(local_code, b.view()["joining"]);
    a.answer(inbound["requests"][0]["id"].as_str().unwrap(), true)
        .unwrap();
    let verify = wait(&b, |state| state["requests"][0]["type"] == "verify").await;
    assert_eq!(verify["requests"][0]["code"], local_code);
    assert!(verify["owner"].is_null());
    b.answer(verify["requests"][0]["id"].as_str().unwrap(), true)
        .unwrap();
    wait(&b, |state| {
        state["owner"] == b.id()
            && state["devices"]
                .as_array()
                .is_some_and(|list| list.len() == 1 && list[0]["id"] == a.id())
    })
    .await;
    a.close().await;
    b.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn consecutive_fast_batches_preserve_every_receipt_and_safe_name() {
    let root = TempDir::new().unwrap();
    let a = app(&root.path().join("a"), new_secret()).await;
    let b = app(&root.path().join("b"), new_secret()).await;
    a.create("Home", "desktop").unwrap();
    pair(&a, &b, "Phone").await;
    b.set_auto_all(true).unwrap();
    let mut events = b.subscribe_incoming();
    let source = root.path().join("original");
    fs::write(&source, b"sample").unwrap();
    for count in [3, 9] {
        let id = state::token();
        for index in 1..=count {
            let batch = BatchInfo {
                id: id.clone(),
                count,
                index,
                kind: Some("image".into()),
                total_bytes: 6 * count as u64,
                offset_bytes: 6 * (index - 1) as u64,
            };
            let name = match index {
                1 => "CON.jpg".into(),
                2 => format!("{}.png", "图".repeat(120)),
                _ => format!("../image:{index}?.jpg"),
            };
            a.send_with_batch(&b.id(), &source, &name, Some(&source), Some(batch))
                .await
                .unwrap();
        }
        // Simulate a UI that didn't run at all during this batch.
        for index in 1..=count {
            assert!(events.try_recv().unwrap().is_null());
            let item = events.try_recv().unwrap();
            assert_eq!(item["batch"]["id"], id);
            assert_eq!(item["batch"]["index"], index);
            assert_eq!(item["status"], "done");
            let path = Path::new(item["path"].as_str().unwrap());
            assert_eq!(path.parent().unwrap(), b.inbox());
            assert_eq!(fs::read(path).unwrap(), b"sample");
        }
        assert!(events.try_recv().is_err());
    }
    assert_eq!(fs::read_dir(b.inbox()).unwrap().count(), 12);
    assert_eq!(fs::read(&source).unwrap(), b"sample");
    a.close().await;
    b.close().await;
}

async fn read_center_request(stream: &mut tokio::net::TcpStream) -> (String, Value) {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};

    let mut stream = BufReader::new(stream);
    let mut request_line = String::new();
    stream.read_line(&mut request_line).await.unwrap();
    let mut length = None;
    loop {
        let mut line = String::new();
        assert!(stream.read_line(&mut line).await.unwrap() > 0);
        if line == "\r\n" {
            break;
        }
        if let Some((key, value)) = line.split_once(':')
            && key.eq_ignore_ascii_case("content-length")
        {
            length = Some(value.trim().parse().unwrap());
        }
    }
    let mut body = vec![0; length.unwrap()];
    stream.read_exact(&mut body).await.unwrap();
    (request_line, serde_json::from_slice(&body).unwrap())
}

async fn reply_with_roster(stream: &mut tokio::net::TcpStream, roster: Value) {
    use tokio::io::AsyncWriteExt;

    let body = json!({"code": 0, "data": roster}).to_string();
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await.unwrap();
}

#[tokio::test]
async fn a_visible_roster_refresh_wakes_the_heartbeat_after_redemption() {
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let root = TempDir::new().unwrap();
    let app = app(root.path(), new_secret()).await;
    let id = app.id();
    let peer = SecretKey::from_bytes(&new_secret()).public().to_string();
    let next_member = peer.clone();
    let service = tokio::spawn(async move {
        let mut members = vec![json!({
            "id": id, "kind": "desktop", "name": "Local", "last": now(), "until": 0,
        })];
        for (path, expected_key, expected_value) in [
            ("/v1/auth/redeem", "token", "fixture-grant"),
            ("/v1/device/list", "registration", "fixture-registration"),
        ] {
            let (mut connection, _) = timeout(Duration::from_secs(4), listener.accept())
                .await
                .unwrap()
                .unwrap();
            let (request, envelope) = read_center_request(&mut connection).await;
            assert_eq!(request, format!("POST {path} HTTP/1.1\r\n"));
            assert_eq!(envelope["id"], id);
            let payload: Value = serde_json::from_str(envelope["body"].as_str().unwrap()).unwrap();
            assert_eq!(payload[expected_key], expected_value);
            if path == "/v1/device/list" {
                members.push(json!({
                    "id": next_member, "kind": "web", "name": "New peer", "last": now(), "until": 0,
                }));
            }
            reply_with_roster(
                &mut connection,
                json!({
                    "account": "test", "registration": "fixture-registration",
                    "members": members, "expires": now() + 100,
                }),
            )
            .await;
        }
    });

    app.directory_action(json!({
        "op": "redeem", "url": url, "name": "Local", "token": "fixture-grant",
    }))
    .await
    .unwrap();
    assert_eq!(app.view()["center"]["account"], "test");
    app.action(json!({"op":"refreshDirectory"})).unwrap();
    let view = wait(&app, |view| view["devices"][0]["id"] == peer).await;
    assert_eq!(view["devices"][0]["centerOnline"], true);
    assert_eq!(view["devices"][0]["online"], false);
    service.await.unwrap();
    app.close().await;
}

#[tokio::test]
async fn a_new_center_member_and_existing_peer_confirm_each_other_within_two_seconds() {
    use tokio::{net::TcpListener, sync::oneshot, time::Instant};

    let root = TempDir::new().unwrap();
    let existing = app(&root.path().join("existing"), new_secret()).await;
    let joining = app(&root.path().join("joining"), new_secret()).await;
    let unlisted = app(&root.path().join("unlisted"), new_secret()).await;
    local(&existing, &joining);
    local(&existing, &unlisted);
    let unlisted_conn = unlisted.connect(&existing.id(), &[]).await.unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let old_id = existing.id();
    let new_id = joining.id();
    let old =
        json!({"id": old_id, "kind": "desktop", "name": "Existing", "last": now(), "until": 0});
    let new =
        json!({"id": new_id, "kind": "desktop", "name": "Joining", "last": now(), "until": 0});
    let roster = |members: Value| {
        json!({"url": url, "account": "test", "registration": "test",
            "members": members, "expires": now() + 100})
    };
    let updated = roster(json!([old, new]));
    existing
        .update_directory(serde_json::from_value(roster(json!([old]))).unwrap())
        .unwrap();
    assert!(!existing.lock().trusted(&old_id, &new_id));

    let (requested, first_request) = oneshot::channel();
    let response = updated.clone();
    let request_id = old_id.clone();
    let center = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (request, envelope) = read_center_request(&mut stream).await;
        assert_eq!(request, "POST /v1/device/list HTTP/1.1\r\n");
        assert_eq!(envelope["id"], request_id);
        requested.send(()).unwrap();
        sleep(Duration::from_millis(100)).await;
        reply_with_roster(&mut stream, response).await;
        drop(stream);
        assert!(
            timeout(Duration::from_secs(1), listener.accept())
                .await
                .is_err()
        );
    });

    let foreground = existing.management.lock().await;
    let started = Instant::now();
    joining
        .update_directory(serde_json::from_value(updated).unwrap())
        .unwrap();
    let (time_to_existing, time_to_route, denied, ()) = timeout(Duration::from_secs(2), async {
        tokio::join!(
            async {
                wait(&existing, |view| view["devices"][0]["id"] == new_id).await;
                started.elapsed()
            },
            async {
                wait(&joining, |view| {
                    view["devices"][0]["online"] == true && view["devices"][0]["route"].is_string()
                })
                .await;
                wait(&existing, |view| {
                    view["devices"][0]["online"] == true && view["devices"][0]["route"].is_string()
                })
                .await;
                started.elapsed()
            },
            async {
                first_request.await.unwrap();
                let (mut tx, mut rx) = unlisted_conn.open_bi().await.unwrap();
                write(&mut tx, &Request::Sync { group: None })
                    .await
                    .unwrap();
                tx.finish().unwrap();
                read::<Reply>(&mut rx).await.unwrap()
            },
            async {
                sleep(Duration::from_millis(150)).await;
                drop(foreground);
            },
        )
    })
    .await
    .expect("active local devices should confirm their routes before the next heartbeat");
    assert!(matches!(denied, Reply::Denied { .. }));
    assert!(!existing.lock().trusted(&old_id, &unlisted.id()));
    eprintln!("Existing peer roster: {time_to_existing:?}; both routes: {time_to_route:?}");

    center.await.unwrap();
    joining.close().await;
    existing.close().await;
    unlisted.close().await;
}

#[tokio::test]
async fn a_stalled_cached_connection_uses_a_fresh_route_in_the_first_probe() {
    let root = TempDir::new().unwrap();
    let a = app(root.path(), new_secret()).await;
    let peer = Transport::bind(SecretKey::from_bytes(&new_secret()), false, None)
        .await
        .unwrap();
    let id = peer.ep.id().to_string();
    a.hints.lock().unwrap().insert(
        id.clone(),
        (SocketAddr::from(([127, 0, 0, 1], peer.port)), now()),
    );
    let endpoint = peer.ep.clone();
    let (resolved, keep_connections) = tokio::sync::oneshot::channel();
    let responder = tokio::spawn(async move {
        let stalled = endpoint.accept().await.unwrap().await.unwrap();
        let (_stalled_tx, mut rx) = stalled.accept_bi().await.unwrap();
        assert!(matches!(
            read::<Request>(&mut rx).await.unwrap(),
            Request::Sync { .. }
        ));
        let fresh = endpoint.accept().await.unwrap().await.unwrap();
        let (mut tx, mut rx) = fresh.accept_bi().await.unwrap();
        assert!(matches!(
            read::<Request>(&mut rx).await.unwrap(),
            Request::Sync { .. }
        ));
        write(&mut tx, &Reply::Pong).await.unwrap();
        tx.finish().unwrap();
        keep_connections.await.unwrap();
    });

    let cached = a.connect(&id, &[]).await.unwrap();
    a.attach_outbound(&id, &cached);
    let started = tokio::time::Instant::now();
    a.update_directory(
        serde_json::from_value(json!({
            "account": "test", "url": "http://127.0.0.1:0",
            "registration": "test", "expires": now() + 100,
            "members": [
                {"id": a.id(), "name": "Local", "kind": "desktop", "last": now(), "until": 0},
                {"id": id, "name": "Remote", "kind": "desktop", "last": now(), "until": 0}
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    timeout(
        Duration::from_secs(2),
        wait(&a, |view| {
            view["devices"][0]["online"] == true && view["devices"][0]["route"].is_string()
        }),
    )
    .await
    .expect("a stalled cached stream should not hold up a healthy new connection");
    assert_ne!(a.warm_conn(&id).unwrap().stable_id(), cached.stable_id());
    eprintln!("Fallback route: {:?}", started.elapsed());
    resolved.send(()).unwrap();
    responder.await.unwrap();
    a.close().await;
    peer.ep.close().await;
}

#[tokio::test]
async fn a_recent_directory_member_does_not_claim_a_working_route() {
    let root = TempDir::new().unwrap();
    let app = app(root.path(), new_secret()).await;
    let peer = SecretKey::from_bytes(&new_secret()).public();
    app.update_directory(
        serde_json::from_value(json!({
            "account": "test", "url": "http://127.0.0.1:0",
            "registration": "test", "expires": now() + 100,
            "members": [
                {"id": app.id(), "name": "Local", "kind": "desktop", "last": now(), "until": 0},
                {"id": peer.to_string(), "name": "Remote", "kind": "desktop", "last": now(), "until": 0}
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    let view = app.view();
    let peer = &view["devices"][0];
    assert_eq!(peer["centerOnline"], true);
    assert_eq!(peer["online"], false);
    assert!(peer["route"].is_null());
    app.close().await;
}

#[tokio::test]
async fn presence_without_selected_path_does_not_claim_internet() {
    let root = TempDir::new().unwrap();
    let a = app(&root.path().join("a"), new_secret()).await;
    a.create("A", "desktop").unwrap();
    let member = Member {
        id: iroh::SecretKey::from_bytes(&new_secret())
            .public()
            .to_string(),
        name: "On LAN".into(),
        kind: "phone".into(),
        hints: vec![],
    };
    {
        let mut s = a.lock();
        s.online(&member.id);
        s.guests.insert(member.id.clone(), (member, now() + 120));
    }
    let view = a.view();
    assert_eq!(view["devices"][0]["online"], true);
    assert!(view["devices"][0]["route"].is_null());
    assert!(view["devices"][0]["link"].is_null());
    a.close().await;
}

#[tokio::test]
async fn solo_local_group_can_join_existing_group() {
    let root = TempDir::new().unwrap();
    let a = app(&root.path().join("a"), new_secret()).await;
    let b = app(&root.path().join("b"), new_secret()).await;
    a.create("Host", "desktop").unwrap();
    b.create("Solo", "desktop").unwrap();
    pair(&a, &b, "Solo").await;
    assert_eq!(a.view()["devices"].as_array().unwrap().len(), 1);
    assert_eq!(b.view()["devices"].as_array().unwrap().len(), 1);
    assert_eq!(b.view()["owner"], b.id());
    a.close().await;
    b.close().await;
}

#[tokio::test]
async fn member_can_leave_local_group() {
    let root = TempDir::new().unwrap();
    let a = app(&root.path().join("a"), new_secret()).await;
    let b = app(&root.path().join("b"), new_secret()).await;
    a.create("Host", "desktop").unwrap();
    pair(&a, &b, "GuestPC").await;
    assert_eq!(b.view()["owner"], b.id());
    assert_eq!(b.view()["devices"].as_array().unwrap().len(), 1);
    b.action(json!({"op": "leaveGroup"})).unwrap();
    let view = b.view();
    assert!(view["me"].is_null());
    assert!(view["owner"].is_null());
    assert!(view["devices"].as_array().unwrap().is_empty());
    assert_eq!(view["revoked"], false);
    a.close().await;
    b.close().await;
}

#[tokio::test]
async fn legacy_member_group_migrates_to_peer_owned_on_open() {
    let root = TempDir::new().unwrap();
    let key_a = SecretKey::from_bytes(&new_secret());
    let seed_b = new_secret();
    let key_b = SecretKey::from_bytes(&seed_b);
    let mut legacy = ruxhop_wire::Group {
        owner: key_a.public().to_string(),
        version: 0,
        members: vec![
            Member {
                id: key_a.public().to_string(),
                name: "HostA".into(),
                kind: "desktop".into(),
                hints: vec![],
            },
            Member {
                id: key_b.public().to_string(),
                name: "PeerB".into(),
                kind: "desktop".into(),
                hints: vec![],
            },
        ],
        signature: String::new(),
    };
    legacy.sign(&key_a).unwrap();
    let dir_b = root.path().join("b");
    let data_b = dir_b.join("data");
    let disk = Disk {
        group: Some(legacy),
        ..Default::default()
    };
    std::fs::create_dir_all(&data_b).unwrap();
    disk.save(&data_b).unwrap();

    let b = app(&dir_b, seed_b).await;
    let view = b.view();
    assert_eq!(view["owner"], key_b.public().to_string());
    assert_eq!(view["me"], "PeerB");
    assert_eq!(view["devices"].as_array().unwrap().len(), 1);
    assert_eq!(view["devices"][0]["id"], key_a.public().to_string());
    // Migrated peer can immediately generate its own pairing code.
    assert!(b.invite().is_ok());
    b.close().await;
}

#[tokio::test]
async fn keep_invite_extends_active_code_and_regenerates_when_expired() {
    let root = TempDir::new().unwrap();
    let a = app(&root.path().join("a"), new_secret()).await;
    a.create("Host", "desktop").unwrap();
    let first = a.action(json!({"op": "keepInvite"})).unwrap();
    let first_code = first["invite"]["code"].as_str().unwrap().to_owned();
    let first_ticket = first["invite"]["ticket"].as_str().unwrap().to_owned();

    // Shorten expiry slightly and verify keepInvite extends until without changing the code.
    let shortened = now() + 30;
    a.lock().invite.as_mut().unwrap().until = shortened;
    let kept = a.action(json!({"op": "keepInvite"})).unwrap();
    assert_eq!(kept["invite"]["code"].as_str(), Some(first_code.as_str()));
    assert_eq!(
        kept["invite"]["ticket"].as_str(),
        Some(first_ticket.as_str())
    );
    assert!(kept["invite"]["until"].as_u64().unwrap() > shortened);

    // Once expired, keepInvite transparently generates a fresh ticket.
    a.lock().invite.as_mut().unwrap().until = now().saturating_sub(1);
    let fresh = a.action(json!({"op": "keepInvite"})).unwrap();
    assert_ne!(
        fresh["invite"]["ticket"].as_str(),
        Some(first_ticket.as_str())
    );
    assert!(fresh["invite"]["until"].as_u64().unwrap() > now());
    a.close().await;
}
