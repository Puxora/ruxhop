use super::*;

async fn heartbeat_fixture(engine: &Arc<Engine>) -> (tokio::net::TcpListener, Value) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let roster = json!({
        "account":"test",
        "url":format!("http://{}", listener.local_addr().unwrap()),
        "registration":"fixture-registration",
        "expires":now()+600,
        "members":[{"id":engine.id(),"kind":"desktop","name":"Local","last":now(),"until":0}]
    });
    engine
        .update_directory(serde_json::from_value(roster.clone()).unwrap())
        .unwrap();
    engine.action(json!({"op":"refreshDirectory"})).unwrap();
    (listener, roster)
}

#[tokio::test]
async fn slow_heartbeat_keeps_the_center_connected_and_applies_the_roster() {
    let root = TempDir::new().unwrap();
    let engine = app(root.path(), new_secret()).await;
    let (listener, mut roster) = heartbeat_fixture(&engine).await;
    let (mut socket, _) = timeout(Duration::from_secs(2), listener.accept())
        .await
        .unwrap()
        .unwrap();
    let (line, _) = read_center_request(&mut socket).await;
    assert_eq!(line, "POST /v1/device/list HTTP/1.1\r\n");
    sleep(Duration::from_millis(3500)).await;
    assert_eq!(engine.view()["center"]["disconnected"], false);
    let peer = SecretKey::from_bytes(&new_secret()).public().to_string();
    roster["members"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":peer,"kind":"desktop","name":"Remote","last":now(),"until":0}));
    reply_with_roster(&mut socket, roster).await;
    let view = timeout(
        Duration::from_secs(2),
        wait(&engine, |v| v["devices"][0]["id"] == peer),
    )
    .await
    .unwrap();
    assert_eq!(view["devices"][0]["centerOnline"], true);
    assert_eq!(view["center"]["disconnected"], false);
    engine.close().await;
}

#[tokio::test]
async fn resume_restarts_a_heartbeat_waiting_on_the_previous_connection() {
    let root = TempDir::new().unwrap();
    let engine = app(root.path(), new_secret()).await;
    let (listener, roster) = heartbeat_fixture(&engine).await;
    let (mut previous, _) = timeout(Duration::from_secs(2), listener.accept())
        .await
        .unwrap()
        .unwrap();
    let (line, old_request) = read_center_request(&mut previous).await;
    assert_eq!(line, "POST /v1/device/list HTTP/1.1\r\n");
    engine.action(json!({"op":"resume"})).unwrap();
    let (mut current, _) = timeout(Duration::from_secs(2), listener.accept())
        .await
        .unwrap()
        .unwrap();
    let (line, new_request) = read_center_request(&mut current).await;
    assert_eq!(line, "POST /v1/device/list HTTP/1.1\r\n");
    assert_ne!(old_request["body"], new_request["body"]);
    reply_with_roster(&mut current, roster).await;
    engine.close().await;
}

#[tokio::test]
async fn signed_watch_updates_membership_without_waiting_for_a_heartbeat() {
    let root = TempDir::new().unwrap();
    let engine = app(root.path(), new_secret()).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let id = engine.id();
    let other = SecretKey::from_bytes(&new_secret()).public().to_string();
    let new_member = other.clone();
    let service = tokio::spawn(async move {
        for path in ["/v1/auth/redeem", "/v1/device/watch", "/v1/device/list"] {
            let (mut socket, _) = listener.accept().await.unwrap();
            let (line, envelope) = read_center_request(&mut socket).await;
            assert_eq!(line, format!("POST {path} HTTP/1.1\r\n"));
            let payload: Value = serde_json::from_str(envelope["body"].as_str().unwrap()).unwrap();
            assert_eq!(envelope["id"], id);
            if path == "/v1/device/watch" {
                assert_eq!(payload["cursor"], "a".repeat(32));
                assert_eq!(payload["announce"], true);
                sleep(Duration::from_millis(120)).await;
                reply_with_roster(&mut socket, json!({"changed":true})).await;
                continue;
            }
            let mut members =
                vec![json!({"id":id,"kind":"desktop","name":"Local","last":now(),"until":0})];
            let updated = path.ends_with("list");
            if updated {
                members.push(
                    json!({"id":new_member,"kind":"desktop","name":"Other","last":now(),"until":0}),
                );
            }
            reply_with_roster(&mut socket, json!({
                "account":"test","registration":"fixture-registration","expires":now()+600,
                "presence": if updated {"b".repeat(32)} else {"a".repeat(32)}, "members": members
            })).await;
        }
    });
    engine
        .directory_action(json!({"op":"redeem","url":url,"name":"Local","token":"fixture-grant"}))
        .await
        .unwrap();
    let started = std::time::Instant::now();
    let view = timeout(
        Duration::from_secs(2),
        wait(&engine, |v| v["devices"][0]["id"] == other),
    )
    .await
    .unwrap();
    assert_eq!(view["devices"][0]["centerOnline"], true);
    assert_eq!(view["devices"][0]["online"], false);
    eprintln!(
        "service notification to roster (includes 120 ms hold): {:?}",
        started.elapsed()
    );
    service.await.unwrap();
    engine.close().await;
}

fn roster(a: &Engine, b: &Engine, seen: u64) {
    a.update_directory(
        serde_json::from_value(json!({
            "account":"test","url":"http://127.0.0.1:0","registration":"test","expires":now()+300,
            "members":[{"id":a.id(),"kind":"desktop","name":"A","last":now(),"until":0},
                {"id":b.id(),"kind":"desktop","name":"B","last":seen,"until":0}]
        }))
        .unwrap(),
    )
    .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn new_address_supersedes_a_pending_attempt_and_last_only_wakes_peers() {
    for stale in [true, false] {
        let root = TempDir::new().unwrap();
        let a = app(&root.path().join("observer"), new_secret()).await;
        let b = app(&root.path().join("peer"), new_secret()).await;
        let sink = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        roster(&b, &a, now());
        if stale {
            a.hints
                .lock()
                .unwrap()
                .insert(b.id(), (sink.local_addr().unwrap(), now()));
        }
        roster(&a, &b, now() - 80);
        sleep(Duration::from_millis(180)).await;
        assert_eq!(a.view()["devices"][0]["probing"], stale);
        let started = std::time::Instant::now();
        a.hints.lock().unwrap().insert(
            b.id(),
            (SocketAddr::from(([127, 0, 0, 1], b.port())), now()),
        );
        if stale {
            let prior_probe = a.lock().probing[&b.id()].0;
            a.action(json!({"op":"refreshPresence"})).unwrap();
            assert_eq!(a.lock().probing[&b.id()].0, prior_probe);
            a.action(json!({"op":"refresh"})).unwrap();
        } else {
            roster(&a, &b, now());
        }
        timeout(
            Duration::from_secs(2),
            wait(&a, |v| v["devices"][0]["route"] == "lan"),
        )
        .await
        .unwrap();
        eprintln!(
            "Updated address (stale={stale}) to selected path: {:?}",
            started.elapsed()
        );
        a.close().await;
        b.close().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn slow_preparation_and_sync_leave_no_idle_file_stream() {
    let root = TempDir::new().unwrap();
    let a = app(&root.path().join("sender"), new_secret()).await;
    let b = app(&root.path().join("receiver"), new_secret()).await;
    a.create("A", "desktop").unwrap();
    pair(&a, &b, "B").await;
    let path = root.path().join("fixture.bin");
    fs::write(&path, b"payload").unwrap();
    let permits = a.hash_slots.acquire_many(2).await.unwrap();
    let id = b.id();
    let delay = async {
        wait(&a, |v| v["jobs"][0]["status"] == "hashing").await;
        sleep(Duration::from_millis(200)).await;
        a.action(json!({"op":"refresh"})).unwrap();
        sleep(Duration::from_millis(10600)).await;
        drop(permits);
    };
    let (result, ()) = tokio::join!(a.send(&id, &path, "test.bin"), delay);
    result.unwrap();
    assert_eq!(fs::read(b.inbox().join("test.bin")).unwrap(), b"payload");
    a.close().await;
    b.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn bonjour_candidates_are_private_authorized_and_require_a_handshake() {
    let root = TempDir::new().unwrap();
    let a = app(&root.path().join("android"), new_secret()).await;
    let b = app(&root.path().join("ios"), new_secret()).await;
    assert!(b.peer_service(&b.lock()).is_none());
    roster(&a, &b, now() - 100);
    roster(&b, &a, now() - 100);
    let (tag, port) = b.peer_service(&b.lock()).unwrap();
    assert_eq!(tag.len(), 32);
    assert_eq!(port, b.port());
    let private = SocketAddr::from(([192, 168, 50, 4], port));
    let invalid = SocketAddr::from(([203, 0, 113, 9], port));
    a.observe_peer(&tag, [invalid, SocketAddr::from((private.ip(), 80))]);
    a.observe_peer(&b.id(), [private]);
    a.observe_peer("00000000000000000000000000000000", [private]);
    let (own, _) = a.peer_service(&a.lock()).unwrap();
    a.observe_peer(&own, [private]);
    assert!(a.hint(&b.id()).is_none());
    assert!(a.hint(&a.id()).is_none());
    a.observe_peer(&tag, [invalid, private]);
    assert_eq!(a.hint(&b.id()), Some(private));
    assert_eq!(a.view()["devices"][0]["online"], false);
    a.block_directory();
    assert!(a.peer_service(&a.lock()).is_none());
    a.observe_peer(&tag, [SocketAddr::from(([192, 168, 50, 5], port))]);
    assert_ne!(
        a.hint(&b.id()).map(|addr| addr.ip()),
        Some([192, 168, 50, 5].into())
    );
    a.close().await;
    b.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn one_sided_bonjour_wakes_both_center_devices_without_a_relay() {
    let root = TempDir::new().unwrap();
    let a = app(&root.path().join("android"), new_secret()).await;
    let b = app(&root.path().join("ios"), new_secret()).await;
    roster(&a, &b, now());
    roster(&b, &a, now());
    // A host with no private IPv4 adapter cannot exercise an actual on-link path.
    let hints = b.local_hints();
    if !hints.is_empty() {
        let (tag, _) = b.peer_service(&b.lock()).unwrap();
        a.observe_peer(&tag, hints);
        for peer in [&a, &b] {
            wait(peer, |v| v["devices"][0]["online"] == true).await;
        }
    }
    a.close().await;
    b.close().await;
}
