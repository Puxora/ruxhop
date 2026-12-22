use super::*;
use anyhow::bail;
use iroh::endpoint::{RecvStream, SendStream};
use ruxhop_wire::transport::{self, CANCEL, CANCEL_BATCH, FAILED, FileStream, RECEIPT_CHUNK};
use ruxhop_wire::{BatchInfo, FileInfo, MAX_FILE, Refusal, Reply, WEB_LIMIT, read, write};
use sha2::{Digest, Sha256};
use state::{Job, token};
use std::path::Path;
use tokio::{
    fs::{self, File, OpenOptions},
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt},
    time::{Duration, timeout},
};

const CHUNK: usize = 256 * 1024;
const IDLE: Duration = Duration::from_secs(35);

async fn digest(file: &mut File, mut report: impl FnMut(u64) -> Result<()>) -> Result<String> {
    let mut prepared = 0;
    let mut hash = Sha256::new();
    let mut buf = vec![0; CHUNK];
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        prepared += n as u64;
        report(prepared)?;
    }
    Ok(hex::encode(hash.finalize()))
}
async fn publish(part: &Path, dir: &Path, name: &str) -> Result<PathBuf> {
    let clean = Path::new(name);
    let stem = clean.file_stem().context("filename")?.to_string_lossy();
    let ext = clean
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for n in 0..1000 {
        let to = if n == 0 {
            dir.join(name)
        } else {
            dir.join(format!("{stem} ({n}){ext}"))
        };
        match fs::hard_link(part, &to).await {
            Ok(()) => {
                fs::remove_file(part).await?;
                return Ok(to);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => {
                let mut out = match OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&to)
                    .await
                {
                    Ok(f) => f,
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(e) => return Err(e.into()),
                };
                let mut f = File::open(part).await?;
                tokio::io::copy(&mut f, &mut out).await?;
                out.sync_all().await?;
                fs::remove_file(part).await?;
                return Ok(to);
            }
        }
    }
    bail!("limit")
}
impl Engine {
    pub async fn send(self: &Arc<Self>, peer: &str, source: &Path, name: &str) -> Result<()> {
        self.send_with_batch(peer, source, name, Some(source), None)
            .await
    }
    pub async fn send_with_origin(
        self: &Arc<Self>,
        peer: &str,
        source: &Path,
        name: &str,
        origin: Option<&Path>,
    ) -> Result<()> {
        self.send_with_batch(peer, source, name, origin, None).await
    }
    pub async fn send_with_batch(
        self: &Arc<Self>,
        peer: &str,
        source: &Path,
        name: &str,
        origin: Option<&Path>,
        batch: Option<BatchInfo>,
    ) -> Result<()> {
        self.send_queued(peer, source, name, origin, batch, || true)
            .await
    }
    pub async fn send_queued(
        self: &Arc<Self>,
        peer: &str,
        source: &Path,
        name: &str,
        origin: Option<&Path>,
        batch: Option<BatchInfo>,
        active: impl FnOnce() -> bool,
    ) -> Result<()> {
        if let Some(info) = &batch {
            info.check()?;
        }
        let (member, peer_name) = {
            let s = self.lock();
            ensure!(s.trusted(&self.id(), peer), "unknown");
            let m = s.member(peer).context("unknown")?;
            let display = s.display(m).clone();
            (m.clone(), Some(display))
        };
        let name = ruxhop_wire::filename::portable_name(name);
        let metadata = fs::symlink_metadata(source).await?;
        let size = metadata.len();
        ensure!(
            metadata.is_file() && size <= MAX_FILE && (member.kind != "web" || size <= WEB_LIMIT),
            "limit"
        );
        let id = token();
        self.lock().jobs.insert(
            id.clone(),
            Job {
                id: id.clone(),
                incoming: false,
                peer: peer.into(),
                peer_name,
                name: name.clone(),
                size,
                done: 0,
                prepared: 0,
                status: "hashing".into(),
                error: None,
                time: now(),
                path: origin.map(|p| p.to_string_lossy().into_owned()),
                batch: batch.clone(),
            },
        );
        // A queue cancellation can arrive during metadata I/O, before the job exists.
        // Once registered, the normal per-job cancellation path covers every later race.
        if !active() {
            let result = Err(anyhow::anyhow!("cancelled"));
            self.complete(&id, &result);
            return result;
        }
        let result = tokio::select! {
            res=self.upload(&id,member,source,&name,size,batch)=>res,
            _=self.wait_cancelled(&id,peer)=>Err(anyhow::anyhow!("cancelled"))
        };
        let result = result.map_err(|e| {
            if transport::batch_cancelled(&e) || self.stopping_batch(&id) {
                anyhow::anyhow!("batchCancelled")
            } else if transport::cancelled(&e) {
                anyhow::anyhow!("cancelled")
            } else if e.is::<tokio::time::error::Elapsed>() || transport::disconnected(&e) {
                anyhow::anyhow!("offline")
            } else {
                e
            }
        });
        self.complete(&id, &result);
        result
    }
    async fn wait_untrusted(&self, peer: &str) {
        loop {
            tokio::time::sleep(Duration::from_millis(350)).await;
            if !self.lock().trusted(&self.id(), peer) {
                return;
            }
        }
    }
    async fn wait_cancelled(&self, id: &str, peer: &str) {
        loop {
            tokio::time::sleep(Duration::from_millis(60)).await;
            let s = self.lock();
            if s.cancelled.contains(id) || !s.trusted(&self.id(), peer) {
                break;
            }
        }
    }
    async fn upload(
        self: &Arc<Self>,
        id: &str,
        m: Member,
        source: &Path,
        name: &str,
        size: u64,
        batch: Option<BatchInfo>,
    ) -> Result<()> {
        let mut f = File::open(source).await.context("sourceRead")?;
        let hashing = async {
            let _slot = self.hash_slots.acquire().await?;
            let hash = digest(&mut f, |n| {
                if let Some(job) = self.lock().jobs.get_mut(id) {
                    job.prepared = n;
                }
                Ok(())
            })
            .await
            .context("sourceRead")?;
            ensure!(f.metadata().await?.len() == size, "sourceChanged");
            self.progress(id, 0, "connecting")?;
            Ok::<_, anyhow::Error>(hash)
        };
        // A later Sync implicitly opens lower QUIC stream IDs at the receiver.
        // Warm the connection only. Do not reserve a stream while hashing.
        let (hash, _warm) = tokio::try_join!(hashing, async {
            self.connect_warm(&m.id, &m.hints).await.context("offline")
        })?;
        let (c, tx, rx) = self.open_file_stream(&m).await.context("offline")?;
        let _transfer_link = self.track_connection(&m.id, &c);
        let file = FileInfo {
            name: name.into(),
            size,
            hash,
            batch,
        };
        file.check()?;
        self.progress(id, 0, "waiting")?;
        self.lock().online(&m.id);
        let mut guard = FileStream::new(tx, rx);
        let tx = &mut guard.tx;
        let rx = &mut guard.rx;
        let files = file
            .batch
            .as_ref()
            .and_then(|b| self.lock().batches.files(&m.id, false, b));
        write(tx, &file.offer_with_listing(files.is_some()))
            .await
            .context("offline")?;
        let (offset, progress, listing) =
            match timeout(Duration::from_secs(125), read(rx)).await?? {
                Reply::Ready {
                    offset,
                    progress,
                    listing,
                    ..
                } => (offset, progress, listing),
                Reply::Denied { reason } => return Err(reason.into()),
                _ => bail!("file"),
            };
        ensure!(offset <= size, "file");
        if listing {
            timeout(
                IDLE,
                batches::write_listing(tx, files.as_deref().context("file")?),
            )
            .await??;
        }
        f.seek(std::io::SeekFrom::Start(offset)).await?;
        tx.set_priority(-1)?;
        self.progress(id, offset, "sending")?;
        let send = async {
            let mut done = offset;
            let mut buf = vec![0; CHUNK];
            while done < size {
                let n = (size - done).min(CHUNK as u64) as usize;
                f.read_exact(&mut buf[..n]).await.context("sourceRead")?;
                timeout(IDLE, tx.write_all(&buf[..n])).await??;
                done += n as u64;
                if !progress {
                    self.progress(id, done, "sending")?;
                }
            }
            tx.finish()?;
            Ok::<_, anyhow::Error>(())
        };
        if progress {
            let feedback =
                transport::receipts(rx, offset, size, |n| self.progress(id, n, "sending"));
            // Allow large transfers to run indefinitely while data is flowing.
            let receive = async {
                tokio::pin!(feedback);
                loop {
                    let previous = self.lock().jobs.get(id).map(|j| j.done);
                    match timeout(IDLE, &mut feedback).await {
                        Ok(result) => return result,
                        Err(_) => ensure!(
                            self.lock().jobs.get(id).map(|j| j.done) != previous,
                            "offline"
                        ),
                    }
                }
            };
            tokio::try_join!(send, receive)?;
        } else {
            send.await?;
        }
        self.progress(id, size, "verifying")?;
        ensure!(
            matches!(
                timeout(Duration::from_secs(240), read(rx)).await??,
                Reply::Saved
            ),
            "file"
        );
        guard.armed = false;
        self.lock().online(&m.id);
        Ok(())
    }
    pub(crate) async fn receive(
        &self,
        peer: &str,
        file: &FileInfo,
        progress: bool,
        listing: bool,
        tx: &mut SendStream,
        rx: &mut RecvStream,
    ) -> Result<Reply> {
        file.check()?;
        if let Some(batch) = &file.batch
            && self.lock().batches.skip(peer, batch)
        {
            let code = if listing { CANCEL_BATCH } else { CANCEL };
            let _ = rx.stop(code.into());
            let _ = tx.reset(code.into());
            bail!("cancelled");
        }
        if matches!(self.options.acceptance, Acceptance::Reject) {
            return Ok(Reply::Denied {
                reason: Refusal::ReceiveOff,
            });
        }
        if self.options.max_bytes.is_some_and(|max| file.size > max) {
            return Ok(Reply::Denied {
                reason: Refusal::TooLarge,
            });
        }
        let (auto, name) = {
            let s = self.lock();
            ensure!(s.trusted(&self.id(), peer), "unknown");
            let m = s.member(peer).context("unknown")?;
            ensure!(m.kind != "web" || file.size <= WEB_LIMIT, "limit");
            let is_guest = s.guests.contains_key(peer);
            let permitted = match self.options.acceptance {
                Acceptance::Stored => s.disk.auto_all || s.auto_receive(peer),
                Acceptance::Confirm | Acceptance::Reject => false,
                Acceptance::Selected => s.auto_receive(peer),
                Acceptance::Trusted => true,
            };
            (!is_guest && permitted, s.display(m).clone())
        };
        if !auto {
            if self.options.unattended {
                let reason = match self.options.acceptance {
                    Acceptance::Selected if !self.lock().guests.contains_key(peer) => {
                        Refusal::NotAllowed
                    }
                    _ => Refusal::ManualOnly,
                };
                return Ok(Reply::Denied { reason });
            }
            let prompt = self.decision(json!({
                "type": "offer",
                "name": name,
                "peer": peer,
                "file": file.name,
                "size": file.size,
                "batch": file.batch,
            }));
            let consent = tokio::select! {
                yes=prompt=>yes,
                _=tx.stopped()=>None,
                _=self.wait_untrusted(peer)=>return Ok(Reply::DENIED),
            };
            if consent != Some(true) {
                let reason = if consent.is_some() {
                    Refusal::Declined
                } else {
                    Refusal::NoResponse
                };
                return Ok(Reply::Denied { reason });
            }
        }
        let key = hex::encode(Sha256::digest(format!(
            "{}:{}:{}",
            peer, file.hash, file.name
        )));
        let id = token();
        let remaining = if self.options.available.is_some() {
            let part = self.inbox.join(format!(".ruxhop-{key}.part"));
            let offset = fs::symlink_metadata(part)
                .await
                .ok()
                .filter(|m| m.is_file() && m.len() <= file.size)
                .map_or(0, |m| m.len());
            file.size - offset
        } else {
            file.size
        };
        {
            let mut s = self.lock();
            ensure!(s.trusted(&self.id(), peer), "unknown");
            if let Some(available) = &self.options.available {
                // Reserve the outstanding writes of concurrent jobs before admitting another.
                let needed = s
                    .jobs
                    .values()
                    .filter(|j| j.incoming)
                    .fold(remaining, |sum, j| {
                        sum.saturating_add(j.size.saturating_sub(j.done))
                    });
                if needed > available() {
                    return Ok(Reply::Denied {
                        reason: Refusal::NoSpace,
                    });
                }
            }
            ensure!(
                s.receiving.len() < 6 && s.receiving.insert(key.clone()),
                "busy"
            );
            let peer_name = s.member(peer).map(|m| s.display(m).clone());
            s.jobs.insert(
                id.clone(),
                Job {
                    id: id.clone(),
                    incoming: true,
                    peer: peer.into(),
                    peer_name,
                    name: file.name.clone(),
                    size: file.size,
                    done: 0,
                    prepared: 0,
                    status: "receiving".into(),
                    error: None,
                    time: now(),
                    path: None,
                    batch: file.batch.clone(),
                },
            );
        }
        let _ = self.incoming_tx.send(Value::Null);
        let ask_list = listing
            && file
                .batch
                .as_ref()
                .is_some_and(|b| self.lock().batches.files(peer, true, b).is_none());
        let download_res = tokio::select! {
            res = self.download(&id, &key, file, (progress, ask_list), tx, rx) => res,
            _ = self.wait_cancelled(&id, peer) => Err(anyhow::anyhow!("cancelled")),
        };
        let result = match download_res {
            Ok(saved) => {
                self.set_job_path(&id, &saved);
                Ok(())
            }
            Err(err) => {
                if self.lock().cancelled.contains(&id) {
                    let code = if listing && self.stopping_batch(&id) {
                        CANCEL_BATCH
                    } else {
                        CANCEL
                    };
                    let _ = rx.stop(code.into());
                    let _ = tx.reset(code.into());
                } else {
                    let _ = rx.stop(FAILED.into());
                }
                Err(err)
            }
        };
        self.lock().receiving.remove(&key);
        let result = result.map_err(|e| {
            if transport::cancelled(&e) {
                anyhow::anyhow!("cancelled")
            } else {
                e
            }
        });
        self.complete(&id, &result);
        result.map(|_| Reply::Saved)
    }
    async fn download(
        &self,
        id: &str,
        key: &str,
        file: &FileInfo,
        (progress, listing): (bool, bool),
        tx: &mut SendStream,
        rx: &mut RecvStream,
    ) -> Result<PathBuf> {
        let part = self.inbox.join(format!(".ruxhop-{key}.part"));
        if let Ok(meta) = fs::symlink_metadata(&part).await {
            ensure!(meta.is_file(), "file");
        }
        let mut f = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&part)
            .await?;
        let mut done = f.metadata().await?.len();
        if done > file.size {
            f.set_len(0).await?;
            done = 0;
        }
        f.seek(std::io::SeekFrom::Start(done)).await?;
        self.progress(id, done, "receiving")?;
        write(
            tx,
            &Reply::Ready {
                offset: done,
                progress,
                listing,
                direct_answer: None,
                direct_receive_window: None,
            },
        )
        .await?;
        if listing {
            let peer = self.lock().jobs.get(id).context("cancelled")?.peer.clone();
            self.read_listing(rx, &peer, file.batch.as_ref().context("file")?)
                .await?;
        }
        let mut buf = vec![0; if progress { RECEIPT_CHUNK } else { CHUNK }];
        while done < file.size {
            let n = (file.size - done).min(buf.len() as u64) as usize;
            timeout(IDLE, rx.read_exact(&mut buf[..n])).await??;
            f.write_all(&buf[..n]).await?;
            done += n as u64;
            self.progress(id, done, "receiving")?;
            if progress {
                timeout(IDLE, write(tx, &Reply::Progress { done })).await??;
            }
        }
        timeout(IDLE, rx.read_to_end(0)).await??;
        f.sync_all().await?;
        f.rewind().await?;
        self.progress(id, done, "verifying")?;
        let actual = {
            let _slot = self.hash_slots.acquire().await?;
            digest(&mut f, |_| Ok(())).await?
        };
        drop(f);
        if actual != file.hash {
            fs::remove_file(&part).await?;
            bail!("hash")
        }
        self.progress(id, done, "verifying")?;
        let saved = publish(&part, &self.inbox, &file.name).await?;
        Ok(saved)
    }
}
