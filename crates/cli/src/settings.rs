use anyhow::{Context, Result, bail, ensure};
use ruxhop_core::{Acceptance, Engine, EngineOptions};
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::PathBuf,
    sync::Arc,
};
use tempfile::NamedTempFile;
use zeroize::Zeroizing;

#[derive(Clone, Debug)]
pub struct Paths {
    pub root: PathBuf,
    pub socket: PathBuf,
    pub home: PathBuf,
    pub custom: bool,
}

pub struct TerminalOptions {
    pub dynamic: bool,
    pub color: bool,
    pub rich: bool,
}

pub fn terminal_options() -> TerminalOptions {
    let term = env::var("TERM").unwrap_or_default();
    TerminalOptions {
        dynamic: term != "dumb",
        color: env::var_os("NO_COLOR").is_none(),
        rich: term.contains("256color") || env::var_os("COLORTERM").is_some(),
    }
}

fn absolute_var(key: &str) -> Option<PathBuf> {
    env::var_os(key)
        .map(PathBuf::from)
        .filter(|v| v.is_absolute())
}

impl Paths {
    pub fn load() -> Result<Self> {
        let home = absolute_var("HOME").context("home")?;
        let custom = env::var_os("RUXHOP_HOME").is_some();
        let root = if custom {
            absolute_var("RUXHOP_HOME").context("home")?
        } else {
            absolute_var("XDG_STATE_HOME")
                .unwrap_or_else(|| home.join(".local/state"))
                .join("ruxhop")
        };
        let socket = root.join("control.sock");
        ensure!(socket.as_os_str().len() < 108, "socketPath");
        Ok(Self {
            root,
            socket,
            home,
            custom,
        })
    }

    pub fn prepare(&self) -> Result<()> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.root)?;
        let meta = self.root.symlink_metadata()?;
        ensure!(
            meta.is_dir()
                && meta.uid() == rustix::process::geteuid().as_raw()
                && meta.mode() & 0o077 == 0,
            "privateDir"
        );
        Ok(())
    }

    pub fn acquire(&self) -> Result<File> {
        self.prepare()?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(self.root.join("instance.lock"))?;
        file.try_lock().map_err(|_| anyhow::anyhow!("busy"))?;
        Ok(file)
    }

    pub fn key(&self) -> Result<Zeroizing<[u8; 32]>> {
        let path = self.root.join("identity.key");
        if path.try_exists()? {
            let file = File::options()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(&path)
                .context("identity")?;
            let meta = file.metadata()?;
            ensure!(
                meta.is_file()
                    && meta.len() == 32
                    && meta.permissions().mode() & 0o077 == 0
                    && meta.uid() == rustix::process::geteuid().as_raw(),
                "identity"
            );
            let mut key = Zeroizing::new([0; 32]);
            std::io::Read::read_exact(&mut &file, &mut *key).context("identity")?;
            return Ok(key);
        }
        ensure!(!self.root.join("devices.json").try_exists()?, "identity");
        let key = Zeroizing::new(ruxhop_core::new_secret());
        let mut tmp = NamedTempFile::new_in(&self.root)?;
        tmp.write_all(&key[..])?;
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(path)?;
        Ok(key)
    }

    pub fn read(&self) -> Result<Settings> {
        let file = self.root.join("settings.json");
        if !file.try_exists()? {
            let host = fs::read_to_string("/etc/hostname").unwrap_or_default();
            return Ok(Settings {
                name: if ruxhop_wire::valid_name(host.trim()) {
                    host.trim()
                } else {
                    "Linux"
                }
                .into(),
                receive_dir: self.home.join("RuxHop"),
                internet: false,
                auto_receive: Mode::Selected,
                language: Language::detect(),
                max_size: ruxhop_wire::MAX_FILE,
                min_free: 0,
            });
        }
        let cfg: Settings = serde_json::from_slice(&fs::read(file)?).context("config")?;
        cfg.validate(self)?;
        Ok(cfg)
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Off,
    Manual,
    Selected,
    All,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Language {
    #[serde(rename = "zh-CN")]
    Zh,
    #[serde(rename = "en-US")]
    En,
}

impl Language {
    pub fn detect() -> Self {
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|k| env::var(k).ok().filter(|s| !s.is_empty()))
            .unwrap_or_default();
        if locale.starts_with("en") {
            Self::En
        } else {
            Self::Zh
        }
    }
    pub fn t<'a>(self, zh: &'a str, en: &'a str) -> &'a str {
        if self == Self::Zh { zh } else { en }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Settings {
    pub name: String,
    pub receive_dir: PathBuf,
    pub internet: bool,
    pub auto_receive: Mode,
    pub language: Language,
    pub max_size: u64,
    pub min_free: u64,
}

pub fn boolean(value: &str) -> Result<bool> {
    match value {
        "true" | "on" => Ok(true),
        "false" | "off" => Ok(false),
        _ => bail!("invalid"),
    }
}

fn bytes(value: &str) -> Result<u64> {
    let v = value.trim().to_ascii_uppercase();
    let n = v.find(|c: char| !c.is_ascii_digit()).unwrap_or(v.len());
    let unit = match &v[n..] {
        "" | "B" => 1,
        "K" | "KIB" => 1024,
        "M" | "MIB" => 1024 * 1024,
        "G" | "GIB" => 1024 * 1024 * 1024,
        _ => bail!("invalid"),
    };
    v[..n]
        .parse::<u64>()
        .ok()
        .and_then(|v| v.checked_mul(unit))
        .context("invalid")
}

impl Settings {
    pub fn validate(&self, paths: &Paths) -> Result<()> {
        ensure!(ruxhop_wire::valid_name(&self.name), "name");
        ensure!(
            self.receive_dir.is_absolute()
                && !self.receive_dir.starts_with(&paths.root)
                && (1..=ruxhop_wire::MAX_FILE).contains(&self.max_size),
            "config"
        );
        Ok(())
    }
    pub fn set(&mut self, key: &str, value: &str) -> Result<()> {
        match key {
            "name" => self.name = value.trim().to_string(),
            "receive-dir" => self.receive_dir = value.into(),
            "internet" => self.internet = boolean(value)?,
            "auto-receive" => {
                self.auto_receive = match value {
                    "off" => Mode::Off,
                    "manual" | "false" => Mode::Manual,
                    "selected" => Mode::Selected,
                    "all" | "true" => Mode::All,
                    _ => bail!("invalid"),
                }
            }
            "language" => {
                self.language = match value {
                    "en" | "en-US" => Language::En,
                    "zh" | "zh-CN" => Language::Zh,
                    _ => bail!("invalid"),
                }
            }
            "min-free" => self.min_free = bytes(value)?,
            "max-size" => self.max_size = bytes(value)?,
            _ => bail!("invalid"),
        }
        Ok(())
    }

    pub fn save(&self, paths: &Paths) -> Result<()> {
        self.validate(paths)?;
        let mut tmp = NamedTempFile::new_in(&paths.root)?;
        serde_json::to_writer_pretty(&mut tmp, self)?;
        tmp.write_all(b"\n")?;
        tmp.as_file().sync_all()?;
        tmp.persist(paths.root.join("settings.json"))?;
        Ok(())
    }

    pub async fn open(&self, paths: &Paths, role: Role) -> Result<Arc<Engine>> {
        self.validate(paths)?;
        let dir = self.receive_dir.clone();
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
            .context("inbox")?;
        let inbox = dir.canonicalize().context("inbox")?;
        ensure!(!inbox.starts_with(paths.root.canonicalize()?), "inbox");
        let floor = self.min_free;
        let options = EngineOptions {
            acceptance: match (role, self.auto_receive) {
                (Role::Once, _) | (_, Mode::Off) => Acceptance::Reject,
                (_, Mode::Manual) => Acceptance::Confirm,
                (_, Mode::Selected) => Acceptance::Selected,
                (_, Mode::All) => Acceptance::Trusted,
            },
            unattended: role != Role::Foreground,
            disable_clipboard: true,
            max_bytes: Some(self.max_size),
            available: Some(Box::new(move || {
                rustix::fs::statvfs(&dir).map_or(0, |s| {
                    s.f_bavail.saturating_mul(s.f_frsize).saturating_sub(floor)
                })
            })),
        };
        Engine::open_with_options(
            *paths.key()?,
            paths.root.clone(),
            inbox,
            self.internet,
            options,
        )
        .await
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Once,
    Foreground,
    Background,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checked_sizes_and_modes() {
        assert_eq!(bytes("1GiB").unwrap(), 1 << 30);
        assert!(bytes("18446744073709551615K").is_err());
        assert!(bytes("12.5").is_err());
        assert!(bytes("-1").is_err());
        assert!(boolean("yes").is_err());
    }
}
