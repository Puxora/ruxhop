//! Shared transport for a single local command. Authentication belongs to each host.
use crate::send::Queue;
use anyhow::{Context, Result, bail, ensure};
use ruxhop_core::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    time::{sleep, timeout},
};

#[derive(Serialize, Deserialize)]
pub enum Call {
    View,
    Monitor,
    Cancel {
        id: String,
        whole: bool,
    },
    Login {
        name: String,
        credentials: Value,
        internet: Option<bool>,
    },
    Logout,
    Set(String, String),
    Allow(String, bool),
    Senders(Vec<String>),
    Create(String),
    Invite,
    InviteConnection(Option<String>),
    CancelInvite,
    Join(String, String),
    Connect {
        code: String,
        name: String,
        url: Option<String>,
        center_only: bool,
    },
    Revoke(String),
    Answer(String, bool),
    Send {
        peer: String,
        paths: Vec<PathBuf>,
    },
    Submit {
        peer: String,
        paths: Vec<PathBuf>,
    },
    Task(String),
    Recipients {
        manage: bool,
    },
    Stop,
}

pub fn check_source(path: &Path, state: &Path) -> Result<PathBuf> {
    let meta = std::fs::symlink_metadata(path).context("file")?;
    ensure!(meta.is_dir() || meta.is_file(), "protected");
    let source = path.canonicalize().context("file")?;
    ensure!(
        !source.starts_with(state) && !state.starts_with(&source),
        "protected"
    );
    ensure!(source.to_str().is_some(), "filename");
    Ok(source)
}

pub fn validate(
    app: &Engine,
    peer: &str,
    paths: Vec<PathBuf>,
    state: &Path,
) -> Result<Vec<PathBuf>> {
    ensure!(!paths.is_empty() && paths.len() <= 500, "limit");
    ensure!(
        app.view()["devices"]
            .as_array()
            .is_some_and(|list| list.iter().any(|d| d["id"] == peer)),
        "unknown"
    );
    let root = state.canonicalize().context("privateDir")?;
    paths
        .into_iter()
        .map(|p| {
            ensure!(p.is_absolute(), "file");
            check_source(&p, &root)
        })
        .collect()
}

// The submitting terminal owns cancellation. Loss of its local socket releases
// the current upload, without cancelling another terminal's batch.
pub async fn transfer(
    queue: &Queue,
    app: &Arc<Engine>,
    peer: &str,
    paths: Vec<PathBuf>,
    stream: &mut (impl AsyncRead + AsyncWrite + Unpin),
) -> Result<Value> {
    let (id, count) = queue.prepare(peer, Some(paths), false)?;
    let run = queue.execute(app.clone(), peer, count);
    tokio::pin!(run);
    let mut byte = [0u8; 1];
    loop {
        tokio::select! {
            result = &mut run => return Ok(result),
            _ = stream.read(&mut byte) => break,
            _ = sleep(Duration::from_millis(200)) => {
                let view = app.view();
                let job = view["jobs"].as_array().and_then(|jobs| {
                    jobs.iter().find(|j| j["incoming"] == false && j["peer"] == peer)
                });
                let link = view["devices"].as_array()
                    .and_then(|ds| ds.iter().find(|d| d["id"] == peer))
                    .map(|d| &d["link"]);
                let packet = json!({"progress":job, "link":link});
                if write_packet(stream, &packet).await.is_err() {
                    break;
                }
            }
        }
    }
    let _ = queue.stop_if(app, Some(&id));
    let _ = run.await;
    bail!("cancelled")
}

const LIMIT: usize = 4 * 1024 * 1024;

pub async fn read_packet<T: serde::de::DeserializeOwned>(
    s: &mut (impl AsyncRead + Unpin),
) -> Result<T> {
    let size = s.read_u32().await? as usize;
    ensure!(size <= LIMIT, "limit");
    let mut buf = zeroize::Zeroizing::new(vec![0; size]);
    s.read_exact(&mut buf).await?;
    Ok(serde_json::from_slice(&buf)?)
}

pub async fn write_packet(s: &mut (impl AsyncWrite + Unpin), value: &impl Serialize) -> Result<()> {
    let body = zeroize::Zeroizing::new(serde_json::to_vec(value)?);
    ensure!(body.len() <= LIMIT, "limit");
    timeout(Duration::from_secs(8), async {
        s.write_u32(body.len() as u32).await?;
        s.write_all(&body).await
    })
    .await??;
    Ok(())
}

pub async fn request(
    s: &mut (impl AsyncRead + AsyncWrite + Unpin),
    call: Call,
    mut progress: impl FnMut(&Value, &Value),
) -> Result<Value> {
    write_packet(s, &call).await?;
    loop {
        let mut packet = timeout(Duration::from_secs(40), read_packet::<Value>(s)).await??;
        if let Some(err) = packet["error"].as_str() {
            bail!("{}", err);
        }
        if packet.get("result").is_some() {
            return Ok(packet["result"].take());
        }
        progress(&packet["progress"], &packet["link"]);
    }
}
