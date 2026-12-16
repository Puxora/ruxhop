use super::*;
use tokio::time::sleep;

async fn call(endpoint: &channel::Endpoint, call: Call) -> Result<Value> {
    let mut client = endpoint.connect().await?;
    control::request(&mut client, call, |_, _| {}).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn native_pipe_policy_and_detached_batch() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let open = |key: &str| {
        Engine::open(
            ruxhop_core::new_secret(),
            root.join(key),
            root.join(key).join("inbox"),
            false,
        )
    };
    let a = open("a").await.unwrap();
    let b = open("b").await.unwrap();
    a.create("A", "desktop").unwrap();
    a.invite().unwrap();
    let ticket = a.view()["invite"]["ticket"].as_str().unwrap().to_owned();
    b.begin_join(&ticket, "B", "desktop").unwrap();
    let wait = |app: Arc<Engine>, field: &'static str| async move {
        timeout(Duration::from_secs(10), async move {
            loop {
                let v = app.view();
                if v[field].as_array().is_some_and(|a| !a.is_empty()) {
                    return v;
                }
                sleep(Duration::from_millis(40)).await;
            }
        })
        .await
        .unwrap()
    };
    let v = wait(a.clone(), "requests").await;
    a.answer(v["requests"][0]["id"].as_str().unwrap(), true)
        .unwrap();
    wait(b.clone(), "devices").await;
    b.preference(&a.id(), "A", true).unwrap();
    let slot = Arc::new(AsyncLock::new(a.clone()));
    let queue = Arc::new(Queue::default());
    let host = DesktopHost::new(slot.clone(), queue.clone(), root.join("a"));
    let endpoint = channel::Endpoint::current(&format!("-test-{}", std::process::id())).unwrap();
    let server = tokio::spawn(host.clone().listen(endpoint.clone()));
    let send = |c| call(&endpoint, c);
    timeout(Duration::from_secs(5), async {
        loop {
            if let Err(e) = send(Call::View).await
                && e.to_string() == "controlDisabled"
            {
                break;
            }
            assert!(!server.is_finished());
            sleep(Duration::from_millis(30)).await;
        }
    })
    .await
    .unwrap();
    let policy = Policy {
        enabled: true,
        ..Policy::default()
    };
    host.set_policy(policy).unwrap();
    assert_eq!(
        DesktopHost::new(slot, queue.clone(), root.join("a")).policy(),
        policy
    );
    let v = send(Call::View).await.unwrap();
    assert_eq!(v["id"], a.id());
    for key in ["invite", "requests", "joining", "clipboard", "clipboardSeq"] {
        assert!(v.get(key).is_none());
    }
    for call in [
        Call::Allow(b.id(), true),
        Call::Logout,
        Call::Stop,
        Call::Set("name".into(), "x".into()),
    ] {
        assert_eq!(send(call).await.unwrap_err().to_string(), "forbidden");
    }
    host.set_policy(Policy {
        read: false,
        send: false,
        cancel: false,
        manage: true,
        ..policy
    })
    .unwrap();
    assert_eq!(
        send(Call::Allow(b.id(), true))
            .await
            .unwrap_err()
            .to_string(),
        "allow"
    );
    a.set_auto_all(false).unwrap();
    b.set_auto_all(false).unwrap();
    assert_eq!(send(Call::Allow(b.id(), true)).await.unwrap()["auto"], true);
    for call in [
        Call::View,
        Call::Monitor,
        Call::Submit {
            peer: b.id(),
            paths: vec![],
        },
        Call::Task("task-0".into()),
        Call::Cancel {
            id: "unknown".into(),
            whole: true,
        },
    ] {
        assert_eq!(send(call).await.unwrap_err().to_string(), "forbidden");
    }
    host.set_policy(policy).unwrap();
    let submit = |paths| {
        send(Call::Submit {
            peer: b.id(),
            paths,
        })
    };
    assert_eq!(
        submit(vec![root.join("a")]).await.unwrap_err().to_string(),
        "protected"
    );
    let file = root.join("report 你好.txt");
    fs::write(&file, b"test").unwrap();
    let receipt = submit(vec![file.clone()]).await.unwrap();
    let id = receipt["taskId"].as_str().unwrap().to_string();
    assert_eq!(receipt["status"], "queued");
    let done = timeout(Duration::from_secs(15), async {
        loop {
            let t = send(Call::Task(id.clone())).await.unwrap();
            if t["running"] == false {
                break t;
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(done["status"], "completed", "{done}");
    assert_eq!(
        fs::read(b.inbox().join("report 你好.txt")).unwrap(),
        b"test"
    );
    assert_eq!(
        queue.attach(a.view())["batch"]["items"][0]["status"],
        "done"
    );
    assert_eq!(
        send(Call::View).await.unwrap()["taskHistory"][0]["taskId"],
        id
    );
    b.preference(&a.id(), "A", false).unwrap();
    let task = submit(vec![file.clone(), file.clone()]).await.unwrap();
    let current = task["taskId"].as_str().unwrap().to_owned();
    wait(b.clone(), "requests").await;
    assert_eq!(submit(vec![file]).await.unwrap_err().to_string(), "busy");
    assert_eq!(
        send(Call::Cancel { id, whole: true })
            .await
            .unwrap_err()
            .to_string(),
        "finished"
    );
    send(Call::Cancel {
        id: current.clone(),
        whole: true,
    })
    .await
    .unwrap();
    timeout(Duration::from_secs(10), async {
        while queue.running() {
            sleep(Duration::from_millis(40)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(
        send(Call::Task(current)).await.unwrap()["status"],
        "cancelled"
    );
    server.abort();
    let _ = server.await;
    a.close().await;
    b.close().await;
}
