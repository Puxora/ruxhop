use super::*;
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
        x.hints
            .lock()
            .unwrap()
            .insert(y.id(), (SocketAddr::from(([127, 0, 0, 1], y.port)), now()));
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
    wait(b, |s| s["me"] == name).await;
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
    a.action(json!({"op":"removeHistory","id":sent_id})).unwrap();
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
    assert!(b.invite().is_err());
    assert!(b.revoke(&a.id()).is_err());
    c.begin_join(&t, "C", "desktop").unwrap();
    wait(&c, |s| s["error"] == "denied").await;
    a.invite().unwrap();
    a.lock().invite.as_mut().unwrap().until = now() - 1;
    let t = a.lock().invite.as_ref().unwrap().ticket.encode().unwrap();
    c.begin_join(&t, "C", "desktop").unwrap();
    wait(&c, |s| s["error"] == "denied").await;
    let denied = |c: Arc<Engine>, a: Arc<Engine>| async move {
        let dest = iroh::EndpointAddr::new(a.ep.id())
            .with_ip_addr(SocketAddr::from(([127, 0, 0, 1], a.port)));
        let conn = c.ep.connect(dest, ALPN).await.unwrap();
        let (mut tx, mut rx) = conn.open_bi().await.unwrap();
        write(&mut tx, &Request::Sync { group: None })
            .await
            .unwrap();
        assert!(matches!(
            read::<Reply>(&mut rx).await.unwrap(),
            Reply::Denied
        ));
    };
    denied(c.clone(), a.clone()).await;
    pair(&a, &c, "C").await;
    wait(&b, |s| s["devices"].as_array().unwrap().len() == 2).await;
    let g = a.lock().disk.group.clone().unwrap();
    let mut fake = g.clone();
    fake.version += 50;
    assert!(b.apply_group(fake).is_err());
    a.revoke(&c.id()).unwrap();
    wait(&b, |s| s["devices"].as_array().unwrap().len() == 1).await;
    b.apply_group(g).unwrap();
    assert!(!b.lock().trusted(&b.id(), &c.id()));
    denied(c.clone(), b.clone()).await;
    c.wake.notify_one();
    wait(&c, |s| s["revoked"] == true).await;
    c.action(json!({"op":"reset"})).unwrap();
    assert!(c.view()["owner"].is_null());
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
            ep,
            dir,
            inbox,
            internet: true,
            port: 0,
            data: Mutex::new(State::default()),
            wake: Notify::new(),
            management: Default::default(),
            http: Default::default(),
            limit: Arc::new(Semaphore::new(10)),
            hints: Mutex::new(HashMap::new()),
            clipboard_tx: tokio::sync::broadcast::channel(32).0,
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
    assert_eq!(a.view()["devices"][0]["route"], "relay");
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
    assert!(matches!(ping().await, Reply::Denied));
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
    // Model a delivered multicast packet, and use real QUIC for the full exchange.
    local(&a, &b);
    b.hints.lock().unwrap().insert(
        format!("{locator}:{}", a.id()),
        (SocketAddr::from(([127, 0, 0, 1], a.port)), now()),
    );
    b.begin_join(&locator, "Work", "desktop").unwrap();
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
    wait(&b, |state| state["owner"] == a.id()).await;
    a.close().await;
    b.close().await;
}
