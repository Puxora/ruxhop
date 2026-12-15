use anyhow::{Context, Result, ensure};
use relayleaf_core::Engine;
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tempfile::NamedTempFile;
use walkdir::WalkDir;
use zip::{ZipWriter, write::SimpleFileOptions};

fn zip_folder(root: &Path) -> Result<NamedTempFile> {
    ensure!(!root.is_symlink(), "file");
    let mut temp = NamedTempFile::new()?;
    let exclude = temp.path().canonicalize()?;
    let mut out = ZipWriter::new(&mut temp);
    for entry in WalkDir::new(root)
        .follow_links(false)
        .min_depth(1)
        .sort_by_file_name()
    {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type().is_symlink() || path.canonicalize()? == exclude {
            continue;
        }
        let relative = path
            .strip_prefix(root)?
            .to_str()
            .context("filename")?
            .replace('\\', "/");
        let opts = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .large_file(entry.metadata()?.len() >= u32::MAX as u64);
        if entry.file_type().is_dir() {
            out.add_directory(relative, opts)?
        } else if entry.file_type().is_file() {
            out.start_file(relative, opts)?;
            std::io::copy(&mut File::open(path)?, &mut out)?;
        }
    }
    out.finish()?;
    Ok(temp)
}
async fn send_one(queue: &Queue, app: &Engine, peer: &str, path: PathBuf) -> Result<()> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .context("filename")?
        .to_owned();
    if path.is_dir() {
        let origin = path.clone();
        let file = tokio::task::spawn_blocking(move || zip_folder(&path)).await??;
        ensure!(!queue.lock().stopped, "cancelled");
        app.send_with_origin(peer, file.path(), &format!("{name}.zip"), Some(&origin))
            .await?;
    } else {
        ensure!(!queue.lock().stopped, "cancelled");
        app.send(peer, &path, &name).await?
    }
    Ok(())
}

use serde_json::{Value, json};
#[derive(Default)]
pub struct Queue(Mutex<Batch>);
#[derive(Default)]
struct Batch {
    peer: String,
    running: bool,
    stopped: bool,
    items: Vec<Item>,
}
struct Item {
    path: PathBuf,
    status: &'static str,
    problem: Option<String>,
}
impl Queue {
    fn lock(&self) -> std::sync::MutexGuard<'_, Batch> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn running(&self) -> bool {
        self.lock().running
    }
    pub fn attach(&self, mut view: Value) -> Value {
        let batch = self.lock();
        if !batch.items.is_empty() {
            view["batch"] = json!({"peer":batch.peer,"running":batch.running,"items":batch.items.iter().map(|item|
                json!({"name":item.path.file_name().unwrap_or_default().to_string_lossy(),
                "status":item.status,"error":item.problem})).collect::<Vec<_>>()});
        }
        view
    }
    pub fn clear(&self) -> Result<()> {
        let mut batch = self.lock();
        ensure!(!batch.running, "busy");
        *batch = Batch::default();
        Ok(())
    }
    pub fn stop(&self, app: &Arc<Engine>) -> Result<()> {
        let mut batch = self.lock();
        batch.stopped = true;
        for item in &mut batch.items {
            if matches!(item.status, "queued" | "sending") {
                item.status = "cancelled";
            }
        }
        for job in app.view()["jobs"].as_array().into_iter().flatten() {
            if job["incoming"] == false && job["peer"] == batch.peer {
                app.action(json!({"op":"cancel","id":job["id"]}))?;
            }
        }
        Ok(())
    }
    pub async fn run(
        &self,
        app: Arc<Engine>,
        peer: &str,
        paths: Option<Vec<PathBuf>>,
    ) -> Result<()> {
        let count = {
            let mut batch = self.lock();
            ensure!(!batch.running, "busy");
            if let Some(paths) = paths {
                ensure!(!paths.is_empty() && paths.len() <= 500, "limit");
                *batch = Batch {
                    peer: peer.into(),
                    items: paths
                        .into_iter()
                        .map(|path| Item {
                            path,
                            status: "queued",
                            problem: None,
                        })
                        .collect(),
                    ..Default::default()
                };
            } else {
                ensure!(peer == batch.peer && !batch.items.is_empty(), "invalid");
                for item in &mut batch.items {
                    if !matches!(item.status, "done" | "denied") {
                        item.status = "queued";
                        item.problem = None;
                    }
                }
            }
            batch.stopped = false;
            batch.running = true;
            batch.items.len()
        };
        for i in 0..count {
            let path = {
                let mut batch = self.lock();
                if batch.stopped {
                    break;
                }
                let item = &mut batch.items[i];
                if item.status != "queued" {
                    continue;
                }
                item.status = "sending";
                item.path.clone()
            };
            let result = send_one(self, &app, peer, path).await;
            let mut batch = self.lock();
            let stopped = batch.stopped;
            let item = &mut batch.items[i];
            item.status = match result {
                Ok(()) => "done",
                Err(_) if stopped => "cancelled",
                Err(e) if e.to_string() == "denied" => "denied",
                Err(e) if e.to_string() == "cancelled" => "cancelled",
                Err(e) => {
                    item.problem = Some(Engine::public_error(&e));
                    "failed"
                }
            }
        }
        self.lock().running = false;
        Ok(())
    }
}
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn continue_on_error_retry_only_failures_and_stop() {
    use tokio::time::{Duration, sleep, timeout};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let open = |key: &str| {
        Engine::open(
            relayleaf_core::new_secret(),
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
    let q = Queue::default();
    let missing = root.join("missing.txt");
    let good = root.join("good.txt");
    std::fs::write(&good, b"second").unwrap();
    let peer = b.id();
    q.run(a.clone(), &peer, Some(vec![missing.clone(), good.clone()]))
        .await
        .unwrap();
    let view = q.attach(a.view());
    assert_eq!(view["batch"]["items"][0]["status"], "failed");
    assert_eq!(view["batch"]["items"][1]["status"], "done");
    assert_eq!(
        std::fs::read(b.inbox().join("good.txt")).unwrap(),
        b"second"
    );
    std::fs::write(&missing, b"retry").unwrap();
    q.run(a.clone(), &peer, None).await.unwrap();
    assert!(b.inbox().join("missing.txt").exists());
    assert!(!b.inbox().join("good (1).txt").exists());
    b.set_auto_all(false).unwrap();
    b.preference(&a.id(), "A", false).unwrap();
    let sending = q.run(a.clone(), &peer, Some(vec![good.clone(), good]));
    let stop = async {
        wait(b.clone(), "requests").await;
        q.stop(&a).unwrap();
    };
    let (result, ()) = tokio::join!(sending, stop);
    result.unwrap();
    let view = q.attach(a.view());
    assert!(
        view["batch"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["status"] == "cancelled")
    );
    a.close().await;
    b.close().await;
}

#[test]
fn archive_layout() {
    let root = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(root.path().join("docs")).unwrap();
    std::fs::write(root.path().join("docs").join("report.txt"), "content").unwrap();
    let file = zip_folder(root.path()).unwrap();
    let mut zip = zip::ZipArchive::new(File::open(file.path()).unwrap()).unwrap();
    assert_eq!(zip.by_name("docs/report.txt").unwrap().size(), 7);
}
