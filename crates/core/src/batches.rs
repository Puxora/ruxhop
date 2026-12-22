//! Peer-scoped hints for live queues. Names are display-only, never used for consent or I/O.
use super::*;
use crate::state::Job;
use iroh::endpoint::{RecvStream, SendStream};
use std::collections::VecDeque;
use tokio::time::{Duration, timeout};

const PAGE: usize = 64;
const KEEP: usize = 16;

struct Entry {
    peer: String,
    incoming: bool,
    id: String,
    files: Arc<Vec<BatchFile>>,
    results: Vec<String>,
    stopped: Option<(u32, u64)>,
}

#[derive(Default)]
pub(crate) struct Batches(VecDeque<Entry>);

impl Batches {
    fn find(&self, peer: &str, incoming: bool, id: &str) -> Option<&Entry> {
        self.0
            .iter()
            .find(|e| e.peer == peer && e.incoming == incoming && e.id == id)
    }

    fn entry(&mut self, peer: &str, incoming: bool, id: &str) -> &mut Entry {
        let entry = self
            .0
            .iter()
            .position(|e| e.peer == peer && e.incoming == incoming && e.id == id)
            .and_then(|i| self.0.remove(i))
            .unwrap_or_else(|| Entry {
                peer: peer.into(),
                incoming,
                id: id.into(),
                files: Arc::default(),
                results: Vec::new(),
                stopped: None,
            });
        self.0.push_front(entry);
        self.0.truncate(KEEP);
        self.0.front_mut().unwrap()
    }

    pub fn finished(&mut self, job: &Job) {
        let Some(batch) = &job.batch else { return };
        let entry = self.entry(&job.peer, job.incoming, &batch.id);
        if let Some(result) = entry
            .results
            .get_mut(batch.index.saturating_sub(1) as usize)
        {
            result.clone_from(&job.status);
        }
    }

    pub fn files(
        &self,
        peer: &str,
        incoming: bool,
        batch: &BatchInfo,
    ) -> Option<Arc<Vec<BatchFile>>> {
        self.find(peer, incoming, &batch.id)
            .filter(|e| e.files.len() == batch.count as usize)
            .map(|e| e.files.clone())
    }

    // Old senders may advance their queue despite a stream cancellation. Refuse
    // only subsequent indices of that exact peer and batch. An explicit retry
    // starts at the cancelled file (or earlier), clearing this marker.
    pub fn skip(&mut self, peer: &str, batch: &BatchInfo) -> bool {
        let Some(entry) = self
            .0
            .iter_mut()
            .find(|e| e.peer == peer && e.incoming && e.id == batch.id)
        else {
            return false;
        };
        if let Some((index, when)) = entry.stopped {
            if batch.index > index && now().saturating_sub(when) < 3600 {
                return true;
            }
            entry.stopped = None;
        }
        false
    }
}

impl Engine {
    pub fn send_parallelism(&self, peer: &str) -> usize {
        let s = self.lock();
        // Older browser receivers own a single writable sink.
        if s.member(peer).is_some_and(|m| m.kind == "web") {
            return 1;
        }
        let route = self
            .conns
            .lock()
            .ok()
            .and_then(|map| map.get(peer).and_then(|c| c.snapshot().route));
        match route {
            Some("lan") => 4,
            Some("direct") => 3,
            _ => 2,
        }
    }

    pub fn batch_started(&self, peer: &str) -> bool {
        self.lock()
            .jobs
            .values()
            .any(|j| !j.incoming && j.peer == peer && j.status == "sending")
    }

    pub fn cancel_outgoing(&self, peer: &str, batch: &str) {
        self.cancel_outgoing_item(peer, batch, 0)
    }

    pub fn cancel_outgoing_item(&self, peer: &str, batch: &str, index: usize) {
        let mut s = self.lock();
        let ids: Vec<_> = s
            .jobs
            .values()
            .filter(|j| {
                !j.incoming
                    && j.peer == peer
                    && j.batch
                        .as_ref()
                        .is_some_and(|b| b.id == batch && (index == 0 || b.index as usize == index))
            })
            .map(|j| j.id.clone())
            .collect();
        s.cancelled.extend(ids);
    }

    pub fn stage_batch(&self, peer: &str, id: &str, mut files: Vec<BatchFile>) {
        for file in &mut files {
            file.name = ruxhop_wire::filename::portable_name(&file.name);
        }
        let mut state = self.lock();
        let entry = state.batches.entry(peer, false, id);
        entry.stopped = None;
        entry.results.resize(files.len(), String::new());
        entry.files = Arc::new(files);
    }

    /// Only a live job ID is actionable. Never retarget by position or by peer.
    pub fn cancel_transfer(&self, id: &str, whole: bool) -> Result<()> {
        let mut s = self.lock();
        let job = s.jobs.get(id).context("finished")?.clone();
        if whole && let Some(batch) = job.batch {
            let matching: Vec<_> = s
                .jobs
                .values()
                .filter(|other| {
                    other.peer == job.peer
                        && other.incoming == job.incoming
                        && other.batch.as_ref().is_some_and(|v| v.id == batch.id)
                })
                .map(|j| j.id.clone())
                .collect();
            s.cancelled.extend(matching);
            s.batches.entry(&job.peer, job.incoming, &batch.id).stopped =
                Some((batch.index, now()));
        }
        s.cancelled.insert(id.to_string());
        Ok(())
    }

    pub(crate) fn stopping_batch(&self, id: &str) -> bool {
        let s = self.lock();
        s.jobs.get(id).is_some_and(|j| {
            j.batch
                .as_ref()
                .and_then(|b| s.batches.find(&j.peer, j.incoming, &b.id))
                .is_some_and(|e| e.stopped.is_some())
        })
    }

    /// Keep pending filenames off normal snapshots, history and --json.
    pub fn active_lists(&self) -> Value {
        let s = self.lock();
        let mut lists = serde_json::Map::new();
        for job in s.jobs.values() {
            if let Some(batch) = &job.batch
                && let Some(e) = s.batches.find(&job.peer, job.incoming, &batch.id)
                && e.files.len() == batch.count as usize
            {
                lists.insert(
                    job.id.clone(),
                    json!({"files":e.files.as_ref(),"results":e.results}),
                );
            }
        }
        Value::Object(lists)
    }

    pub(crate) async fn read_listing(
        &self,
        rx: &mut RecvStream,
        peer: &str,
        batch: &BatchInfo,
    ) -> Result<()> {
        let count = batch.count as usize;
        let mut files = Vec::with_capacity(count);
        while files.len() < count {
            let page: Vec<BatchFile> =
                timeout(Duration::from_secs(15), ruxhop_wire::read(rx)).await??;
            ensure!(page.len() == PAGE.min(count - files.len()), "file");
            ensure!(
                page.iter()
                    .all(|f| f.name == ruxhop_wire::filename::portable_name(&f.name)),
                "filename"
            );
            files.extend(page);
        }
        let mut s = self.lock();
        let entry = s.batches.entry(peer, true, &batch.id);
        entry.results.resize(count, String::new());
        entry.files = Arc::new(files);
        Ok(())
    }
}

// Every page fits into MAX_HEADER even for 500 long UTF-8 names. A legacy
// receiver never requests pages, so its first byte is always a file byte.
pub(crate) async fn write_listing(tx: &mut SendStream, files: &[BatchFile]) -> Result<()> {
    for page in files.chunks(PAGE) {
        ruxhop_wire::write(tx, &page).await?;
    }
    Ok(())
}
