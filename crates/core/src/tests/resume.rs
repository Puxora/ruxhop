use super::*;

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
