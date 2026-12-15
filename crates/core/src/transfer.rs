use super::*;
use anyhow::bail;
use iroh::endpoint::{RecvStream, SendStream};
use ruxhop_wire::transport::{self, CANCEL, FAILED, FileStream, RECEIPT_CHUNK};
use ruxhop_wire::{BatchInfo, FileInfo, MAX_FILE, Reply, WEB_LIMIT, read, write};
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

async fn digest(file: &mut File) -> Result<String> {
    let mut hash = Sha256::new();
    let mut buf = vec![0; CHUNK];
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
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
        if let Some(info) = &batch {
            info.check()?;
        }
        let member = {
            let s = self.lock();
            ensure!(s.trusted(&self.id(), peer), "unknown");
            s.member(peer).context("unknown")?.clone()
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
                name: name.clone(),
                size,
                done: 0,
                status: "hashing".into(),
                time: now(),
                path: origin.map(|p| p.to_string_lossy().into_owned()),
                batch: batch.clone(),
            },
        );
        let result = tokio::select! {
            res=self.upload(&id,member,source,&name,size,batch)=>res,
            _=self.wait_cancelled(&id,peer)=>Err(anyhow::anyhow!("cancelled"))
        };
        let result = result.map_err(|e| {
            if transport::cancelled(&e) {
                anyhow::anyhow!("cancelled")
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
        let mut f = File::open(source).await?;
        let hashing = async {
            let hash = digest(&mut f).await?;
            self.progress(id, 0, "connecting")?;
            Ok::<_, anyhow::Error>(hash)
        };
        let (hash, (c, tx, rx)) = tokio::try_join!(hashing, self.open_file_stream(&m))?;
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
        write(tx, &file.into_offer()).await?;
        let Reply::Ready { offset, progress } =
            timeout(Duration::from_secs(125), read(rx)).await??
        else {
            bail!("denied")
        };
        ensure!(offset <= size, "file");
        f.seek(std::io::SeekFrom::Start(offset)).await?;
        tx.set_priority(-1)?;
        self.progress(id, offset, "sending")?;
        let send = async {
            let mut done = offset;
            let mut buf = vec![0; CHUNK];
            while done < size {
                let n = (size - done).min(CHUNK as u64) as usize;
                f.read_exact(&mut buf[..n]).await?;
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
        file: FileInfo,
        progress: bool,
        tx: &mut SendStream,
        rx: &mut RecvStream,
    ) -> Result<Reply> {
        file.check()?;
        let (auto, name) = {
            let s = self.lock();
            ensure!(s.trusted(&self.id(), peer), "unknown");
            let m = s.member(peer).context("unknown")?;
            ensure!(m.kind != "web" || file.size <= WEB_LIMIT, "limit");
            let is_guest = s.guests.contains_key(peer);
            (
                !is_guest && (s.disk.auto_all || s.auto_receive(peer)),
                s.display(m).clone(),
            )
        };
        if !auto {
            let prompt = self.ask(json!({
                "type": "offer",
                "name": name,
                "file": file.name,
                "size": file.size,
                "batch": file.batch,
            }));
            let consent = tokio::select! {
                yes=prompt=>yes,
                _=tx.stopped()=>false,
                _=self.wait_untrusted(peer)=>false,
            };
            if !consent {
                return Ok(Reply::Denied);
            }
        }
        let key = hex::encode(Sha256::digest(format!(
            "{}:{}:{}",
            peer, file.hash, file.name
        )));
        let id = token();
        {
            let mut s = self.lock();
            ensure!(s.trusted(&self.id(), peer), "unknown");
            ensure!(
                s.receiving.len() < 6 && s.receiving.insert(key.clone()),
                "busy"
            );
            s.jobs.insert(
                id.clone(),
                Job {
                    id: id.clone(),
                    incoming: true,
                    peer: peer.into(),
                    name: file.name.clone(),
                    size: file.size,
                    done: 0,
                    status: "receiving".into(),
                    time: now(),
                    path: None,
                    batch: file.batch.clone(),
                },
            );
        }
        let _ = self.incoming_tx.send(Value::Null);
        let download_res = tokio::select! {
            res = self.download(&id, &key, &file, progress, tx, rx) => res,
            _ = self.wait_cancelled(&id, peer) => {
                let _ = rx.stop(CANCEL.into());
                let _ = tx.reset(CANCEL.into());
                Err(anyhow::anyhow!("cancelled"))
            }
        };
        let result = match download_res {
            Ok(saved) => {
                self.set_job_path(&id, &saved);
                Ok(())
            }
            Err(err) => {
                let _ = rx.stop(FAILED.into());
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
        progress: bool,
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
            },
        )
        .await?;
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
        let actual = digest(&mut f).await?;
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
