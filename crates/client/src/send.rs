use anyhow::{Context, Result, ensure};
use ruxhop_core::{BatchFile, BatchInfo, Engine};
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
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
        let relative = path.strip_prefix(root)?.to_str().context("filename")?;
        // A backslash in a Unix leaf must not become a ZIP traversal component.
        #[cfg(unix)]
        ensure!(!relative.contains('\\'), "filename");
        let relative = relative.replace('\\', "/");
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
fn is_image_path(path: &Path) -> bool {
    if path.is_dir() {
        return false;
    }
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "heic" | "heif" | "avif" | "svg"
    )
}

fn measure_item_size(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_file() {
        return meta.len();
    }
    if meta.is_dir() {
        let mut total = 0u64;
        for entry in WalkDir::new(path)
            .follow_links(false)
            .min_depth(1)
            .into_iter()
            .take(10_000)
        {
            let Ok(entry) = entry else { continue };
            if !entry.file_type().is_symlink()
                && entry.file_type().is_file()
                && let Ok(m) = entry.metadata()
            {
                total = total.saturating_add(m.len());
            }
        }
        return total;
    }
    0
}

fn next_batch_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("b{nanos:x}")
}

async fn send_one(
    queue: &Queue,
    app: &Arc<Engine>,
    peer: &str,
    path: PathBuf,
    batch_meta: Option<BatchInfo>,
) -> Result<u64> {
    let name = path
        .file_name()
        .context("filename")?
        .to_string_lossy()
        .into_owned();
    if path.is_dir() {
        let origin = path.clone();
        let file = tokio::task::spawn_blocking(move || zip_folder(&path)).await??;
        ensure!(!queue.lock().stopped, "cancelled");
        let actual_size = file.as_file().metadata().map(|m| m.len()).unwrap_or(0);
        let adjusted = batch_meta.map(|mut info| {
            let min_total = info.offset_bytes.saturating_add(actual_size);
            if info.total_bytes < min_total {
                info.total_bytes = min_total;
            }
            info
        });
        app.send_with_batch(
            peer,
            file.path(),
            &format!("{name}.zip"),
            Some(&origin),
            adjusted,
        )
        .await?;
        Ok(actual_size)
    } else {
        ensure!(!queue.lock().stopped, "cancelled");
        let actual_size = std::fs::symlink_metadata(&path)
            .map(|m| m.len())
            .unwrap_or(0);
        app.send_with_batch(peer, &path, &name, Some(&path), batch_meta)
            .await?;
        Ok(actual_size)
    }
}

use serde_json::{Value, json};
#[derive(Default)]
pub struct Queue {
    batch: Mutex<Batch>,
    completed: Mutex<std::collections::VecDeque<Value>>,
}
#[derive(Default)]
struct Batch {
    id: String,
    peer: String,
    kind: Option<String>,
    total_bytes: u64,
    done_bytes: u64,
    running: bool,
    stopped: bool,
    detached: bool,
    items: Vec<Item>,
}
struct Item {
    path: PathBuf,
    size: u64,
    status: &'static str,
    problem: Option<String>,
}
impl Queue {
    fn lock(&self) -> std::sync::MutexGuard<'_, Batch> {
        self.batch.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn running(&self) -> bool {
        self.lock().running
    }
    fn snapshot(batch: &Batch) -> Value {
        json!({
            "id":batch.id,"peer":batch.peer,"kind":batch.kind,
            "totalBytes":batch.total_bytes,"doneBytes":batch.done_bytes,"running":batch.running,
            "items":batch.items.iter().map(|item|json!({
                "name":item.path.file_name().unwrap_or_default().to_string_lossy(),
                "size":item.size,"status":item.status,"error":item.problem
            })).collect::<Vec<_>>()
        })
    }
    pub fn attach(&self, mut view: Value) -> Value {
        let batch = self.lock();
        if !batch.items.is_empty() {
            view["batch"] = Self::snapshot(&batch);
        }
        view
    }
    fn report(batch: &Batch) -> Value {
        let mut value = Self::snapshot(batch);
        let done = batch.items.iter().filter(|i| i.status == "done").count();
        let phase = if batch.running {
            if batch.items.iter().all(|i| i.status == "queued") {
                "queued"
            } else {
                "running"
            }
        } else if done == batch.items.len() {
            "completed"
        } else if done > 0 {
            "partial"
        } else if batch.items.iter().all(|i| i.status == "cancelled") {
            "cancelled"
        } else {
            "failed"
        };
        value["taskId"] = json!(format!("task-{}", batch.id));
        value["status"] = json!(phase);
        value["completedFiles"] = json!(done);
        value["sentBytes"] = json!(
            batch
                .items
                .iter()
                .filter(|i| i.status == "done")
                .map(|i| i.size)
                .sum::<u64>()
        );
        value
    }
    fn summary(report: &Value) -> Value {
        json!({"taskId":report["taskId"],"peer":report["peer"],"status":report["status"],
            "sentBytes":report["sentBytes"],"count":report["items"].as_array().map(Vec::len),
            "totalBytes":report["totalBytes"],"completedFiles":report["completedFiles"]})
    }

    pub fn tasks(&self, active: bool) -> Value {
        if active {
            let batch = self.lock();
            return if batch.running && batch.detached {
                json!([Self::summary(&Self::report(&batch))])
            } else {
                json!([])
            };
        }
        let completed = self.completed.lock().unwrap_or_else(|e| e.into_inner());
        Value::Array(completed.iter().map(Self::summary).collect())
    }

    pub fn forget_tasks(&self) {
        self.completed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    pub fn task(&self, app: &Engine, id: &str) -> Result<Value> {
        let batch = self.lock();
        if batch.detached && batch.running && id.strip_prefix("task-") == Some(batch.id.as_str()) {
            let mut report = Self::report(&batch);
            if let Some(job) = app.view()["jobs"].as_array().and_then(|jobs| {
                jobs.iter().find(|j| {
                    j["incoming"] == false
                        && j["peer"] == batch.peer
                        && j["batch"]["id"] == batch.id
                })
            }) {
                report["current"] = job.clone();
            }
            return Ok(report);
        }
        self.completed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|v| v["taskId"] == id)
            .cloned()
            .context("taskMissing")
    }
    pub fn submit(
        self: &Arc<Self>,
        app: Arc<Engine>,
        peer: String,
        paths: Vec<PathBuf>,
    ) -> Result<Value> {
        let (id, count) = self.prepare(&app, &peer, Some(paths), true)?;
        let queue = self.clone();
        tokio::spawn(async move {
            queue.execute(app, &peer, count).await;
        });
        Ok(json!({"taskId":format!("task-{id}"),"status":"queued","count":count}))
    }
    pub fn cancel(&self, app: &Arc<Engine>, id: &str, whole: bool) -> Result<()> {
        if let Some(batch) = id.strip_prefix("task-") {
            ensure!(whole, "invalid");
            self.stop_if(app, Some(batch))
        } else {
            app.cancel_transfer(id, whole)
        }
    }
    pub fn clear(&self) -> Result<()> {
        let mut batch = self.lock();
        ensure!(!batch.running, "busy");
        *batch = Batch::default();
        Ok(())
    }
    pub fn stop(&self, app: &Arc<Engine>) -> Result<()> {
        self.stop_if(app, None)
    }
    pub(crate) fn stop_if(&self, app: &Arc<Engine>, expected: Option<&str>) -> Result<()> {
        let mut batch = self.lock();
        if let Some(id) = expected {
            ensure!(batch.running && batch.id == id, "finished");
        }
        batch.stopped = true;
        for item in &mut batch.items {
            if matches!(item.status, "queued" | "sending") {
                item.status = "cancelled";
                item.problem = Some("cancelledHere".into());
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
        let (_, count) = self.prepare(&app, peer, paths, false)?;
        self.execute(app, peer, count).await;
        Ok(())
    }
    pub(crate) fn prepare(
        &self,
        app: &Engine,
        peer: &str,
        paths: Option<Vec<PathBuf>>,
        detached: bool,
    ) -> Result<(String, usize)> {
        let mut batch = self.lock();
        ensure!(!batch.running, "busy");
        if let Some(paths) = paths {
            ensure!(!paths.is_empty() && paths.len() <= 500, "limit");
            let all_images = paths.iter().all(|p| is_image_path(p));
            let items: Vec<Item> = paths
                .into_iter()
                .map(|path| {
                    let size = measure_item_size(&path);
                    Item {
                        path,
                        size,
                        status: "queued",
                        problem: None,
                    }
                })
                .collect();
            let total_bytes: u64 = items.iter().map(|it| it.size).sum();
            *batch = Batch {
                id: next_batch_id(),
                peer: peer.into(),
                kind: all_images.then(|| "image".to_owned()),
                total_bytes,
                done_bytes: 0,
                items,
                ..Default::default()
            };
        } else {
            ensure!(peer == batch.peer && !batch.items.is_empty(), "invalid");
            let mut total_bytes = 0u64;
            let mut done_bytes = 0u64;
            for item in &mut batch.items {
                if !matches!(item.status, "done" | "denied") {
                    item.size = measure_item_size(&item.path);
                    item.status = "queued";
                    item.problem = None;
                } else {
                    done_bytes = done_bytes.saturating_add(item.size);
                }
                total_bytes = total_bytes.saturating_add(item.size);
            }
            batch.total_bytes = total_bytes;
            batch.done_bytes = done_bytes;
        }
        if batch.items.len() > 1 {
            let files = batch
                .items
                .iter()
                .map(|item| {
                    let mut name = item
                        .path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    if item.path.is_dir() {
                        name.push_str(".zip");
                    }
                    BatchFile {
                        name,
                        size: item.size,
                    }
                })
                .collect();
            app.stage_batch(peer, &batch.id, files);
        }
        batch.stopped = false;
        batch.running = true;
        batch.detached = detached;
        Ok((batch.id.clone(), batch.items.len()))
    }
    pub(crate) async fn execute(&self, app: Arc<Engine>, peer: &str, count: usize) -> Value {
        for i in 0..count {
            let (path, batch_meta) = {
                let mut batch = self.lock();
                if batch.stopped {
                    break;
                }
                if batch.items[i].status != "queued" {
                    continue;
                }
                batch.items[i].status = "sending";
                let path = batch.items[i].path.clone();
                let meta = if count > 1 || batch.detached {
                    Some(BatchInfo {
                        id: batch.id.clone(),
                        index: (i + 1) as u32,
                        count: count as u32,
                        total_bytes: batch.total_bytes,
                        offset_bytes: batch.done_bytes,
                        kind: batch.kind.clone(),
                    })
                } else {
                    None
                };
                (path, meta)
            };
            let result = send_one(self, &app, peer, path, batch_meta).await;
            let mut batch = self.lock();
            let stopped = batch.stopped;
            let prev_size = batch.items[i].size;
            match result {
                Ok(actual_size) => {
                    if actual_size != prev_size {
                        batch.total_bytes = batch
                            .total_bytes
                            .saturating_sub(prev_size)
                            .saturating_add(actual_size);
                        batch.items[i].size = actual_size;
                    }
                    batch.done_bytes = batch.done_bytes.saturating_add(batch.items[i].size);
                    batch.items[i].status = "done";
                }
                Err(_) if stopped => {
                    batch.items[i].status = "cancelled";
                    batch.items[i].problem = Some("cancelledHere".into());
                }
                Err(e) if e.to_string() == "denied" => {
                    batch.done_bytes = batch.done_bytes.saturating_add(prev_size);
                    batch.items[i].status = "denied";
                    batch.items[i].problem = Some(Engine::public_error(&e));
                }
                Err(e) if e.to_string() == "batchCancelled" => {
                    batch.stopped = true;
                    for item in &mut batch.items[i..] {
                        if matches!(item.status, "queued" | "sending") {
                            item.status = "cancelled";
                            item.problem = Some("cancelled".into());
                        }
                    }
                }
                Err(e) if e.to_string() == "cancelled" => {
                    batch.items[i].status = "cancelled";
                }
                Err(e) => {
                    batch.done_bytes = batch.done_bytes.saturating_add(prev_size);
                    batch.items[i].problem = Some(Engine::public_error(&e));
                    batch.items[i].status = "failed";
                }
            }
        }
        let mut batch = self.lock();
        batch.running = false;
        if batch.detached {
            let mut completed = self.completed.lock().unwrap_or_else(|e| e.into_inner());
            completed.push_front(Self::report(&batch));
            completed.truncate(80);
        }
        Self::snapshot(&batch)
    }
}
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn continue_on_error_retry_only_failures_and_stop() {
    use tokio::time::{Duration, sleep, timeout};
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
    // A receiver can end an entire batch, or just skip the active item. The
    // manifest crosses a page boundary and never enters durable job history.
    let first = root.join("first-big.bin");
    File::create(&first).unwrap().set_len(16 << 20).unwrap();
    for whole in [true, false] {
        let next = root.join(if whole { "skip.txt" } else { "keep.txt" });
        std::fs::write(&next, b"next").unwrap();
        let mut paths = vec![first.clone(), next.clone()];
        if whole {
            paths.extend(std::iter::repeat_n(good.clone(), 64));
        }
        let count = paths.len();
        let sending = q.run(a.clone(), &peer, Some(paths));
        let stop = async {
            timeout(Duration::from_secs(20), async {
                loop {
                    let lists = b.active_lists();
                    if let Some((id, list)) = lists.as_object().and_then(|o| o.iter().next()) {
                        assert_eq!(list["files"].as_array().unwrap().len(), count);
                        assert_eq!(
                            list["files"][1]["name"],
                            next.file_name().unwrap().to_str().unwrap()
                        );
                        b.cancel_transfer(id, whole).unwrap();
                        break;
                    }
                    sleep(Duration::from_millis(2)).await;
                }
            })
            .await
            .unwrap();
        };
        let (result, ()) = tokio::join!(sending, stop);
        result.unwrap();
        let view = q.attach(a.view());
        assert_eq!(view["batch"]["items"][0]["status"], "cancelled");
        assert_eq!(
            view["batch"]["items"][1]["status"],
            if whole { "cancelled" } else { "done" }
        );
        assert_eq!(b.inbox().join(next.file_name().unwrap()).exists(), !whole);
        assert!(b.view()["recent"][0]["batch"].get("files").is_none());
        assert!(b.active_lists().as_object().unwrap().is_empty());
    }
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
