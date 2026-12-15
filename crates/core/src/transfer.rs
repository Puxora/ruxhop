use super::*;
use anyhow::bail;
use iroh::endpoint::{RecvStream, SendStream};
use ruxhop_wire::{BatchInfo, FileInfo, MAX_FILE, Reply, Request, WEB_LIMIT, read, write};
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
    pub async fn send(&self, peer: &str, source: &Path, name: &str) -> Result<()> {
        self.send_with_batch(peer, source, name, Some(source), None)
            .await
    }
    pub async fn send_with_origin(
        &self,
        peer: &str,
        source: &Path,
        name: &str,
        origin: Option<&Path>,
    ) -> Result<()> {
        self.send_with_batch(peer, source, name, origin, None).await
    }
    pub async fn send_with_batch(
        &self,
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
                name: name.into(),
                size,
                done: 0,
                status: "hashing".into(),
                time: now(),
                path: origin.map(|p| p.to_string_lossy().into_owned()),
                batch: batch.clone(),
            },
        );
        let result = tokio::select! {
            res=self.upload(&id,member,source,name,size,batch)=>res,
            _=self.wait_cancelled(&id,peer)=>Err(anyhow::anyhow!("cancelled"))
        };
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
        &self,
        id: &str,
        m: Member,
        source: &Path,
        name: &str,
        size: u64,
        batch: Option<BatchInfo>,
    ) -> Result<()> {
        struct SendAbortGuard {
            conn: iroh::endpoint::Connection,
            tx: Option<SendStream>,
            rx: Option<RecvStream>,
            armed: bool,
        }
        impl Drop for SendAbortGuard {
            fn drop(&mut self) {
                if self.armed {
                    if let Some(mut tx) = self.tx.take() {
                        let _ = tx.reset(0u32.into());
                    }
                    if let Some(mut rx) = self.rx.take() {
                        let _ = rx.stop(0u32.into());
                    }
                    self.conn.close(0u32.into(), b"cancelled");
                }
            }
        }
        let mut f = File::open(source).await?;
        let file = FileInfo {
            name: name.into(),
            size,
            hash: digest(&mut f).await?,
            batch,
        };
        file.check()?;
        self.progress(id, 0, "connecting")?;
        let c = self.connect(&m.id, &m.hints).await?;
        self.progress(id, 0, "waiting")?;
        self.lock().online(&m.id, network::path(&c));
        let (tx, rx) = c.open_bi().await?;
        let mut guard = SendAbortGuard {
            conn: c.clone(),
            tx: Some(tx),
            rx: Some(rx),
            armed: true,
        };
        let tx = guard.tx.as_mut().expect("tx");
        let rx = guard.rx.as_mut().expect("rx");
        write(tx, &Request::Offer { file }).await?;
        let Reply::Ready { offset } = timeout(Duration::from_secs(125), read(rx)).await??
        else {
            bail!("denied")
        };
        ensure!(offset <= size, "file");
        f.seek(std::io::SeekFrom::Start(offset)).await?;
        let mut done = offset;
        let mut buf = vec![0; CHUNK];
        self.progress(id, done, "sending")?;
        while done < size {
            let n = ((size - done).min(CHUNK as u64)) as usize;
            f.read_exact(&mut buf[..n]).await?;
            timeout(IDLE, tx.write_all(&buf[..n])).await??;
            done += n as u64;
            self.progress(id, done, "sending")?;
        }
        tx.finish()?;
        self.progress(id, done, "verifying")?;
        ensure!(
            matches!(
                timeout(Duration::from_secs(240), read(rx)).await??,
                Reply::Saved
            ),
            "file"
        );
        guard.armed = false;
        self.lock().online(&m.id, network::path(&c));
        Ok(())
    }
    pub(crate) async fn receive(
        &self,
        peer: &str,
        file: FileInfo,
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
        let download_res = tokio::select! {
            res = self.download(&id, &key, &file, tx, rx) => res,
            _ = self.wait_cancelled(&id, peer) => {
                let _ = rx.stop(0u32.into());
                let _ = tx.reset(0u32.into());
                Err(anyhow::anyhow!("cancelled"))
            }
        };
        let result = match download_res {
            Ok(saved) => {
                self.set_job_path(&id, &saved);
                Ok(())
            }
            Err(err) => {
                let _ = rx.stop(0u32.into());
                Err(err)
            }
        };
        self.lock().receiving.remove(&key);
        self.complete(&id, &result);
        result.map(|_| Reply::Saved)
    }
    async fn download(
        &self,
        id: &str,
        key: &str,
        file: &FileInfo,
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
        write(tx, &Reply::Ready { offset: done }).await?;
        let mut buf = vec![0; CHUNK];
        while done < file.size {
            let n = (file.size - done).min(CHUNK as u64) as usize;
            timeout(IDLE, rx.read_exact(&mut buf[..n])).await??;
            self.progress(id, done, "receiving")?;
            f.write_all(&buf[..n]).await?;
            done += n as u64;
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
