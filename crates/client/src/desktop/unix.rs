use anyhow::{Result, ensure};
use std::{
    fs, io,
    os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt},
    path::PathBuf,
};
use tokio::net::{UnixListener, UnixStream};

#[derive(Clone)]
pub(super) struct Endpoint {
    uid: u32,
    path: PathBuf,
}
impl Endpoint {
    pub fn current(suffix: &str) -> Result<Self> {
        let uid = unsafe { libc::geteuid() };
        let path = PathBuf::from(format!("/tmp/ruxhop-{uid}{suffix}/cli.sock"));
        Ok(Self { uid, path })
    }
    fn check(&self) -> Result<()> {
        let dir = self.path.parent().unwrap();
        let m = fs::symlink_metadata(dir)?;
        ensure!(
            m.is_dir() && m.uid() == self.uid && m.mode() & 0o077 == 0,
            "privateDir"
        );
        Ok(())
    }
    pub async fn bind(self) -> Result<Listener> {
        let dir = self.path.parent().unwrap();
        if let Err(err) = fs::DirBuilder::new().mode(0o700).create(dir)
            && err.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(err.into());
        }
        self.check()?;
        if let Ok(m) = fs::symlink_metadata(&self.path) {
            ensure!(
                m.uid() == self.uid && m.file_type().is_socket(),
                "privateDir"
            );
            match UnixStream::connect(&self.path).await {
                Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {
                    fs::remove_file(&self.path)?
                }
                _ => anyhow::bail!("busy"),
            }
        }
        Ok(Listener {
            inner: UnixListener::bind(&self.path)?,
            endpoint: self,
        })
    }
    pub async fn connect(&self) -> Result<UnixStream> {
        self.check()?;
        let stream = UnixStream::connect(&self.path).await?;
        ensure!(stream.peer_cred()?.uid() == self.uid, "identity");
        Ok(stream)
    }
}
pub(super) struct Listener {
    inner: UnixListener,
    endpoint: Endpoint,
}
impl Listener {
    pub async fn accept(&mut self) -> Result<Option<UnixStream>> {
        let (s, _) = self.inner.accept().await?;
        Ok((s
            .peer_cred()
            .is_ok_and(|cred| cred.uid() == self.endpoint.uid))
        .then_some(s))
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.endpoint.path);
        let _ = fs::remove_dir(self.endpoint.path.parent().unwrap());
    }
}
