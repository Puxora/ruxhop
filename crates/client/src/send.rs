use anyhow::{Context, Result, ensure};
#[cfg(test)]
mod tests;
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

fn zip_folder(root: &Path, active: impl Fn() -> bool) -> Result<NamedTempFile> {
    use std::io::{Read, Write};
    let mut buffer = vec![0u8; 256 * 1024];
    ensure!(!root.is_symlink(), "file");
    let mut temp = NamedTempFile::new()?;
    let exclude = temp.path().canonicalize()?;
    let mut out = ZipWriter::new(&mut temp);
    for entry in WalkDir::new(root)
        .follow_links(false)
        .min_depth(1)
        .sort_by_file_name()
    {
        ensure!(active(), "cancelled");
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
            let mut input = File::open(path)?;
            loop {
                ensure!(active(), "cancelled");
                let n = input.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
                out.write_all(&buffer[..n])?;
            }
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
    queue: &Arc<Lane>,
    app: &Arc<Engine>,
    peer: &str,
    path: PathBuf,
    mut batch: BatchInfo,
) -> Result<u64> {
    let index = (batch.index - 1) as usize;
    let active = || queue.lock().items[index].status == "sending";
    let mut name = path
        .file_name()
        .context("filename")?
        .to_string_lossy()
        .into_owned();
    let archive = if path.is_dir() {
        let origin = path.clone();
        let lane = queue.clone();
        name.push_str(".zip");
        Some(
            tokio::task::spawn_blocking(move || {
                zip_folder(&origin, || lane.lock().items[index].status == "sending")
            })
            .await??,
        )
    } else {
        None
    };
    ensure!(active(), "cancelled");
    let source = archive.as_ref().map_or(path.as_path(), |file| file.path());
    let size = tokio::fs::symlink_metadata(source)
        .await
        .context("sourceRead")?
        .len();
    batch.total_bytes = batch
        .total_bytes
        .max(batch.offset_bytes.saturating_add(size));
    app.send_queued(peer, source, &name, Some(&path), Some(batch), active)
        .await?;
    Ok(size)
}

use serde_json::{Value, json};
use std::collections::VecDeque;
use tokio::sync::Semaphore;

pub struct Queue {
    lanes: Mutex<VecDeque<Arc<Lane>>>,
    completed: Mutex<VecDeque<Value>>,
    slots: Semaphore,
}

impl Default for Queue {
    fn default() -> Self {
        Self {
            lanes: Default::default(),
            completed: Default::default(),
            slots: Semaphore::new(8),
        }
    }
}

// One retryable batch per destination. Never hold a lane lock across I/O.
struct Lane {
    batch: Mutex<Batch>,
    stopped: tokio::sync::watch::Sender<bool>,
}

impl Default for Lane {
    fn default() -> Self {
        Self {
            batch: Mutex::default(),
            stopped: tokio::sync::watch::channel(false).0,
        }
    }
}

impl Lane {
    fn lock(&self) -> std::sync::MutexGuard<'_, Batch> {
        self.batch.lock().unwrap_or_else(|e| e.into_inner())
    }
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
    fn lanes(&self) -> std::sync::MutexGuard<'_, VecDeque<Arc<Lane>>> {
        self.lanes.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn by_peer(&self, peer: &str) -> Result<Arc<Lane>> {
        self.lanes()
            .iter()
            .find(|lane| lane.lock().peer == peer)
            .cloned()
            .context("finished")
    }
    pub fn running(&self) -> bool {
        self.lanes().iter().any(|lane| lane.lock().running)
    }
    pub fn clear_peer(&self, peer: &str, expected: &str) -> Result<()> {
        let mut lanes = self.lanes();
        if let Some(index) = lanes.iter().position(|lane| {
            let b = lane.lock();
            b.peer == peer && b.id == expected && !b.running
        }) {
            lanes.remove(index);
        }
        Ok(())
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
        let batches: Vec<_> = self
            .lanes()
            .iter()
            .map(|lane| Self::snapshot(&lane.lock()))
            .collect();
        if let Some(first) = batches.first() {
            view["batch"] = first.clone();
        }
        view["batches"] = Value::Array(batches);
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
            return Value::Array(
                self.lanes()
                    .iter()
                    .filter_map(|lane| {
                        let b = lane.lock();
                        (b.running && b.detached).then(|| Self::summary(&Self::report(&b)))
                    })
                    .collect(),
            );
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
        for lane in self.lanes().iter() {
            let batch = lane.lock();
            if !batch.detached
                || !batch.running
                || id.strip_prefix("task-") != Some(batch.id.as_str())
            {
                continue;
            }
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
        let (id, count) = self.prepare(&peer, Some(paths), true)?;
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
    pub fn clear_finished(&self) {
        self.lanes().retain(|lane| lane.lock().running);
    }
    pub fn clear(&self) -> Result<()> {
        let mut lanes = self.lanes();
        ensure!(!lanes.iter().any(|lane| lane.lock().running), "busy");
        lanes.clear();
        Ok(())
    }
    pub fn stop(&self, app: &Arc<Engine>) -> Result<()> {
        self.stop_if(app, None)
    }
    pub fn stop_batch(&self, app: &Arc<Engine>, id: &str) -> Result<()> {
        self.stop_if(app, Some(id))
    }
    pub(crate) fn stop_if(&self, app: &Arc<Engine>, expected: Option<&str>) -> Result<()> {
        let lanes = self.lanes();
        let mut matches = lanes.iter().filter(|lane| {
            let b = lane.lock();
            b.running && expected.is_none_or(|id| id == b.id)
        });
        let lane = matches.next().context("finished")?;
        ensure!(matches.next().is_none(), "invalid");
        let mut batch = lane.lock();
        ensure!(batch.running, "finished");
        batch.stopped = true;
        lane.stopped.send_replace(true);
        for item in &mut batch.items {
            if matches!(item.status, "queued" | "sending") {
                item.status = "cancelled";
                item.problem = Some("cancelledHere".into());
            }
        }
        app.cancel_outgoing(&batch.peer, &batch.id);
        Ok(())
    }
    pub fn cancel_item(&self, app: &Arc<Engine>, id: &str, index: usize) -> Result<()> {
        let lanes = self.lanes();
        let lane = lanes
            .iter()
            .find(|l| l.lock().id == id)
            .context("finished")?;
        let mut b = lane.lock();
        let peer = b.peer.clone();
        let item = b.items.get_mut(index).context("invalid")?;
        ensure!(matches!(item.status, "queued" | "sending"), "finished");
        item.status = "cancelled";
        item.problem = Some("cancelledHere".into());
        app.cancel_outgoing_item(&peer, id, index + 1);
        Ok(())
    }
    pub async fn run(
        &self,
        app: Arc<Engine>,
        peer: &str,
        paths: Option<Vec<PathBuf>>,
    ) -> Result<()> {
        let (_, count) = self.prepare(peer, paths, false)?;
        self.execute(app, peer, count).await;
        Ok(())
    }
    pub(crate) fn prepare(
        &self,
        peer: &str,
        paths: Option<Vec<PathBuf>>,
        detached: bool,
    ) -> Result<(String, usize)> {
        let mut lanes = self.lanes();
        let existing = lanes.iter().position(|lane| lane.lock().peer == peer);
        let lane = existing.map(|i| lanes[i].clone()).unwrap_or_default();
        let mut batch = lane.lock();
        ensure!(!batch.running, "busy");
        if let Some(paths) = paths {
            ensure!(!paths.is_empty() && paths.len() <= 500, "limit");
            let items = paths
                .into_iter()
                .map(|path| Item {
                    path,
                    size: 0,
                    status: "queued",
                    problem: None,
                })
                .collect();
            *batch = Batch {
                id: next_batch_id(),
                peer: peer.into(),
                kind: None,
                total_bytes: 0,
                done_bytes: 0,
                items,
                ..Default::default()
            };
        } else {
            ensure!(peer == batch.peer && !batch.items.is_empty(), "invalid");
            let mut done_bytes = 0u64;
            for item in &mut batch.items {
                if !matches!(item.status, "done" | "denied") {
                    item.status = "queued";
                    item.problem = None;
                } else if item.status == "done" {
                    done_bytes = done_bytes.saturating_add(item.size);
                }
            }
            batch.done_bytes = done_bytes;
        }
        if let Some(i) = existing {
            lanes.remove(i);
        }
        lanes.push_front(lane.clone());
        while lanes.len() > 64 {
            if let Some(i) = lanes
                .iter()
                .enumerate()
                .skip(1)
                .rev()
                .find_map(|(i, l)| (!l.lock().running).then_some(i))
            {
                lanes.remove(i);
            } else {
                break;
            }
        }
        lane.stopped.send_replace(false);
        batch.stopped = false;
        batch.running = true;
        batch.detached = detached;
        Ok((batch.id.clone(), batch.items.len()))
    }
    // Directory walks can be slow. Register the lane first so other peers, snapshots
    // and stop requests never wait for filesystem I/O.
    fn measure(lane: &Lane, app: &Engine) -> Result<()> {
        let paths: Vec<_> = lane
            .lock()
            .items
            .iter()
            .map(|item| (item.path.clone(), item.size, item.status))
            .collect();
        let mut files = Vec::with_capacity(paths.len());
        let mut images = true;
        for (path, previous, status) in paths {
            ensure!(!*lane.stopped.borrow(), "cancelled");
            let mut name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            if path.is_dir() {
                name.push_str(".zip");
            }
            images &= is_image_path(&path);
            let size = if status == "queued" {
                measure_item_size(&path)
            } else {
                previous
            };
            files.push(BatchFile { name, size });
        }
        let mut b = lane.lock();
        ensure!(!b.stopped, "cancelled");
        b.kind = images.then(|| "image".to_owned());
        b.total_bytes = files
            .iter()
            .fold(0u64, |n, file| n.saturating_add(file.size));
        for (item, file) in b.items.iter_mut().zip(&files) {
            item.size = file.size;
        }
        if files.len() > 1 {
            app.stage_batch(&b.peer, &b.id, files);
        }
        Ok(())
    }

    async fn worker(&self, lane: &Arc<Lane>, app: &Arc<Engine>, peer: &str, count: usize) {
        let mut stopped = lane.stopped.subscribe();
        loop {
            {
                let b = lane.lock();
                if b.stopped || !b.items.iter().any(|item| item.status == "queued") {
                    return;
                }
            }
            let _permit = tokio::select! {
                _=stopped.wait_for(|s|*s)=>return,
                permit=self.slots.acquire()=>match permit {Ok(p)=>p,Err(_)=>return}
            };
            let (i, path, info) = {
                let mut b = lane.lock();
                if b.stopped {
                    return;
                }
                // Same-name, same-content files share a resumable partial at the receiver.
                let Some(i) = b.items.iter().position(|candidate| {
                    candidate.status == "queued"
                        && !b.items.iter().any(|active| {
                            active.status == "sending"
                                && active.path.file_name() == candidate.path.file_name()
                        })
                }) else {
                    return;
                };
                b.items[i].status = "sending";
                (
                    i,
                    b.items[i].path.clone(),
                    BatchInfo {
                        id: b.id.clone(),
                        index: (i + 1) as u32,
                        count: count as u32,
                        total_bytes: b.total_bytes,
                        offset_bytes: b.done_bytes,
                        kind: b.kind.clone(),
                    },
                )
            };
            let result = send_one(lane, app, peer, path, info).await;
            let mut batch = lane.lock();
            let prev_size = batch.items[i].size;
            match result {
                Ok(actual_size) => {
                    batch.total_bytes = batch
                        .total_bytes
                        .saturating_sub(prev_size)
                        .saturating_add(actual_size);
                    batch.items[i].size = actual_size;
                    batch.done_bytes = batch.done_bytes.saturating_add(actual_size);
                    batch.items[i].status = "done";
                    batch.items[i].problem = None;
                }
                Err(_) if batch.stopped || batch.items[i].status == "cancelled" => {}
                Err(e) if e.to_string() == "batchCancelled" => {
                    batch.stopped = true;
                    lane.stopped.send_replace(true);
                    for item in &mut batch.items {
                        if matches!(item.status, "queued" | "sending") {
                            item.status = "cancelled";
                            item.problem = Some("cancelled".into());
                        }
                    }
                    app.cancel_outgoing(peer, &batch.id);
                }
                Err(e) => {
                    let item = &mut batch.items[i];
                    item.status = match e.to_string().as_str() {
                        "denied" => "denied",
                        "cancelled" => "cancelled",
                        _ => "failed",
                    };
                    item.problem = Some(Engine::public_error(&e));
                }
            }
        }
    }

    pub(crate) async fn execute(&self, app: Arc<Engine>, peer: &str, count: usize) -> Value {
        let Ok(lane) = self.by_peer(peer) else {
            return Value::Null;
        };
        let measure = {
            let lane = lane.clone();
            let app = app.clone();
            tokio::task::spawn_blocking(move || Self::measure(&lane, &app)).await
        };
        if !matches!(measure, Ok(Ok(()))) {
            let mut b = lane.lock();
            for item in &mut b.items {
                if item.status == "queued" {
                    item.status = "failed";
                }
            }
        }
        let width = app.send_parallelism(peer).min(count);
        let additional = async |index: usize| {
            if index >= width {
                return;
            }
            // Multi-page manifests must be negotiated once before later files
            // can overtake the initial listing or a whole-batch refusal.
            if index > 0 && count > 64 {
                loop {
                    let first = lane.lock().items[0].status;
                    if !matches!(first, "queued" | "sending") || app.batch_started(peer) {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(30)).await;
                }
            }
            self.worker(&lane, &app, peer, count).await;
        };
        tokio::join!(additional(0), additional(1), additional(2), additional(3));
        let mut batch = lane.lock();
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
                    // A smaller sibling can reach the receiver first. Target the
                    // intended live file by its job ID, never by map order.
                    let view = b.view();
                    if let Some(id) = view["jobs"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|j| j["name"] == "first-big.bin")
                        .and_then(|job| job["id"].as_str())
                        && let Some(list) = lists.get(id)
                    {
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
    let file = zip_folder(root.path(), || true).unwrap();
    let mut zip = zip::ZipArchive::new(File::open(file.path()).unwrap()).unwrap();
    assert_eq!(zip.by_name("docs/report.txt").unwrap().size(), 7);
}
