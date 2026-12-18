use super::*;
use tokio::time::{Duration, sleep, timeout};

async fn until(engine: &Engine, check: impl Fn(&Value) -> bool) -> Value {
    timeout(Duration::from_secs(6), async {
        loop {
            let v = engine.view();
            if check(&v) {
                return v;
            }
            sleep(Duration::from_millis(15)).await;
        }
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn separate_recipients_overlap_and_cancel_is_scoped() {
    let root = tempfile::tempdir().unwrap();
    let open = |tag: &str| {
        Engine::open(
            ruxhop_core::new_secret(),
            root.path().join(tag),
            root.path().join(tag).join("files"),
            false,
        )
    };
    let a = open("a").await.unwrap();
    let b = open("b").await.unwrap();
    let c = open("c").await.unwrap();
    a.create("A", "desktop").unwrap();
    for (r, name) in [(&b, "B"), (&c, "C")] {
        a.invite().unwrap();
        r.begin_join(
            a.view()["invite"]["ticket"].as_str().unwrap(),
            name,
            "desktop",
        )
        .unwrap();
        let v = until(&a, |v| v["requests"][0]["type"] == "join").await;
        a.answer(v["requests"][0]["id"].as_str().unwrap(), true)
            .unwrap();
        until(r, |v| v["devices"][0]["id"] == a.id()).await;
        r.set_auto_all(false).unwrap();
    }
    const PAYLOAD: usize = 3 * 256 * 1024 + 37;
    let paths: Vec<_> = (0..10)
        .map(|i| {
            let p = root.path().join(format!("file-{i}"));
            std::fs::write(&p, vec![i; PAYLOAD]).unwrap();
            p
        })
        .collect();
    let q = Arc::new(Queue::default());
    let first = q.submit(a.clone(), b.id(), paths.clone()).unwrap();
    until(&b, |v| v["requests"].as_array().unwrap().len() >= 2).await;
    let second = q.submit(a.clone(), c.id(), vec![paths[1].clone()]).unwrap();
    let v = until(&c, |v| v["requests"][0]["type"] == "offer").await;
    let snap = q.attach(a.view());
    assert_eq!(snap["batches"].as_array().unwrap().len(), 2);
    assert!(snap["jobs"].as_array().unwrap().len() <= 8);
    q.cancel(&a, first["taskId"].as_str().unwrap(), true)
        .unwrap();
    c.answer(v["requests"][0]["id"].as_str().unwrap(), true)
        .unwrap();
    timeout(Duration::from_secs(5), async {
        while q.running() {
            sleep(Duration::from_millis(15)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(
        q.task(&a, first["taskId"].as_str().unwrap()).unwrap()["status"],
        "cancelled"
    );
    assert_eq!(
        q.task(&a, second["taskId"].as_str().unwrap()).unwrap()["status"],
        "completed"
    );
    assert_eq!(
        std::fs::read(c.inbox().join("file-1")).unwrap(),
        vec![1; PAYLOAD]
    );
    assert!(!b.inbox().join("file-1").exists());
    // Keep the prompts open to exercise cancellation both before and after a
    // worker has registered a job. A retry should not redeliver saved files.
    let first = q.submit(a.clone(), b.id(), paths.clone()).unwrap();
    until(&b, |v| v["requests"].as_array().unwrap().len() >= 2).await;
    let id = first["taskId"]
        .as_str()
        .unwrap()
        .strip_prefix("task-")
        .unwrap();
    q.cancel_item(&a, id, 9).unwrap();
    q.cancel_item(&a, id, 0).unwrap();
    assert!(q.cancel_item(&a, "unknown-batch", 1).is_err());
    b.set_auto_all(true).unwrap();
    timeout(Duration::from_secs(8), async {
        while q.running() {
            for request in b.view()["requests"].as_array().unwrap() {
                if request["file"] != "file-0" {
                    let _ = b.answer(request["id"].as_str().unwrap(), true);
                }
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let report = q.task(&a, first["taskId"].as_str().unwrap()).unwrap();
    assert_eq!(report["completedFiles"], 8);
    assert_eq!(report["items"][0]["status"], "cancelled");
    assert_eq!(report["items"][9]["status"], "cancelled");
    q.run(a.clone(), &b.id(), None).await.unwrap();
    for (index, path) in paths.iter().enumerate() {
        assert_eq!(
            std::fs::read(b.inbox().join(path.file_name().unwrap())).unwrap(),
            vec![index as u8; PAYLOAD]
        );
    }
    assert_eq!(std::fs::read_dir(b.inbox()).unwrap().count(), paths.len());
    for e in [a, b, c] {
        e.close().await;
    }
}
