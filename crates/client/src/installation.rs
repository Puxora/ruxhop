//! Shared, per-user installation for the desktop app and Linux CLI.
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

const SKILL: &[u8] = include_bytes!("../../../skills/ruxhop/SKILL.md");
const VERSION: &str = env!("CARGO_PKG_VERSION");
fn skill_path(base: &Path) -> PathBuf {
    base.join("ruxhop").join("SKILL.md")
}
fn digest(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}
fn stamp(path: &Path) -> Result<PathBuf> {
    Ok(path.with_file_name(format!(
        ".{}.ruxhop",
        path.file_name().context("file")?.to_string_lossy()
    )))
}
fn read_stamp(record: &Path) -> Result<Value> {
    let meta = record.symlink_metadata()?;
    ensure!(meta.is_file() && meta.len() < 4096, "conflict");
    let value: Value = serde_json::from_slice(&fs::read(record)?)?;
    let hash = value["hash"].as_str().context("conflict")?;
    ensure!(
        hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && value["version"]
                .as_str()
                .and_then(crate::update::parse_semver)
                .is_some(),
        "conflict"
    );
    Ok(value)
}

pub fn state(path: &Path, bytes: &[u8]) -> Result<Value> {
    let m = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(json!({"kind":"missing"})),
        other => other?,
    };
    if !m.is_file() || m.len() > 150 * 1024 * 1024 {
        return Ok(json!({"kind":"conflict"}));
    }
    let existing = fs::read(path)?;
    if existing == bytes && !bytes.is_empty() {
        return Ok(json!({"kind":"current","version":VERSION}));
    }
    let meta = read_stamp(&stamp(path)?).unwrap_or_default();
    if meta["hash"] == digest(&existing) {
        return Ok(json!({"kind":"older","version":meta["version"]}));
    }
    Ok(json!({"kind":"conflict"}))
}
fn write(path: &Path, bytes: &[u8], executable: bool, replace: bool) -> Result<()> {
    let base = path.parent().context("file")?;
    fs::create_dir_all(base)?;
    let mut temp = NamedTempFile::new_in(base)?;
    temp.write_all(bytes)?;
    #[cfg(unix)]
    if executable {
        use std::os::unix::fs::PermissionsExt;
        temp.as_file()
            .set_permissions(fs::Permissions::from_mode(0o755))?;
    }
    #[cfg(windows)]
    let _ = executable;
    temp.as_file().sync_all()?;
    if replace {
        temp.persist(path)?;
    } else {
        temp.persist_noclobber(path)?;
    }
    Ok(())
}
pub fn install(path: &Path, bytes: &[u8], executable: bool) -> Result<()> {
    ensure!(!bytes.is_empty(), "unavailable");
    let current = state(path, bytes)?;
    let record = stamp(path)?;
    let kind = current["kind"].as_str().context("conflict")?;
    match kind {
        "current" if !executable => return Ok(()),
        "current" | "missing" => {}
        "older" if executable => {
            // A user can still start an older portable desktop from Downloads.
            let installed = current["version"].as_str().context("conflict")?;
            ensure!(!crate::update::is_newer(installed, VERSION), "newer");
        }
        "older" => {}
        _ => bail!("conflict"),
    }
    let hash = digest(bytes);
    let replace_record = if kind == "older" {
        true
    } else {
        match record.symlink_metadata() {
            Ok(_) => {
                let previous = read_stamp(&record).context("conflict")?;
                if kind == "current" && previous["hash"] == hash {
                    return Ok(());
                }
                true
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => false,
            Err(err) => return Err(err.into()),
        }
    };
    // The executable and its stamp are separate atomic writes. After a partial
    // upgrade only repair the stamp if the installed bytes match the bundle.
    if kind != "current" {
        write(path, bytes, executable, kind == "older")?;
    }
    write(
        &record,
        &serde_json::to_vec(&json!({"version":VERSION,"hash":hash}))?,
        false,
        replace_record,
    )
}

pub fn export_skill(dir: &Path) -> Result<()> {
    write(&skill_path(dir), SKILL, false, false).context("conflict")
}

pub const SKILL_TARGETS: [&str; 3] = ["global", "codex", "claude"];

pub struct Skills<'a> {
    home: &'a Path,
}

impl<'a> Skills<'a> {
    pub fn new(home: &'a Path) -> Self {
        Self { home }
    }

    fn location(&self, target: &str) -> Result<PathBuf> {
        let root = match target {
            "global" => ".agents",
            "codex" => ".codex",
            "claude" => ".claude",
            _ => bail!("invalid"),
        };
        Ok(skill_path(&self.home.join(root).join("skills")))
    }

    fn inspect(&self, target: &str) -> Result<Value> {
        let path = self.location(target)?;
        let mut status = state(&path, SKILL).unwrap_or_else(|_| json!({"kind":"conflict"}));
        // Codex also reads the shared root. Keep a user's private copy visible
        // if one exists, especially when it contains local edits.
        if target == "codex" && status["kind"] == "missing" {
            let global = self.inspect("global")?;
            if matches!(global["kind"].as_str(), Some("current" | "older")) {
                return Ok(
                    json!({"kind":"viaGlobal","path":global["path"],"version":global["version"]}),
                );
            }
        }
        status["path"] = json!(path);
        Ok(status)
    }

    pub fn status(&self) -> Result<Value> {
        let mut result = json!({});
        for k in SKILL_TARGETS {
            result[k] = self.inspect(k)?;
        }
        Ok(result)
    }

    pub fn install(&self, target: &str) -> Result<Value> {
        let mut result = self.inspect(target)?;
        let changed = match result["kind"].as_str() {
            Some("current" | "viaGlobal") => false,
            Some("missing" | "older") => {
                install(&self.location(target)?, SKILL, false)?;
                result = self.inspect(target)?;
                true
            }
            _ => bail!("conflict"),
        };
        result["changed"] = json!(changed);
        result["target"] = json!(target);
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn install_updates_only_unmodified_copies() {
        let folder = tempfile::tempdir().unwrap();
        let path = skill_path(folder.path());
        install(&path, b"old", false).unwrap();
        install(&path, SKILL, false).unwrap();
        assert_eq!(fs::read(&path).unwrap(), SKILL);
        fs::write(&path, "local change").unwrap();
        assert!(install(&path, SKILL, false).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"local change");
        assert!(install(&folder.path().join("empty"), &[], true).is_err());
    }

    #[test]
    fn interrupted_upgrade_repairs_only_the_stamp_before_next_upgrade() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ruxhop.exe");
        install(&path, b"old", true).unwrap();
        fs::write(&path, b"new").unwrap();
        let before = path.metadata().unwrap().modified().unwrap();
        install(&path, b"new", true).unwrap();
        assert_eq!(path.metadata().unwrap().modified().unwrap(), before);
        assert_eq!(state(&path, b"next").unwrap()["kind"], "older");
        install(&path, b"next", true).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"next");

        let foreign = dir.path().join("other.exe");
        fs::write(&foreign, b"new").unwrap();
        fs::write(stamp(&foreign).unwrap(), b"personal").unwrap();
        assert!(install(&foreign, b"new", true).is_err());
        assert_eq!(fs::read(stamp(&foreign).unwrap()).unwrap(), b"personal");
    }

    #[test]
    fn old_desktop_preserves_newer_cli_and_unrecognized_records() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("ruxhop");
        let record = stamp(&path).unwrap();
        let newer = json!({"version":"99.0.0","hash":digest(b"newer")}).to_string();
        fs::write(&path, b"newer").unwrap();
        fs::write(&record, &newer).unwrap();
        assert_eq!(
            install(&path, b"current", true).unwrap_err().to_string(),
            "newer"
        );
        assert_eq!(fs::read(&path).unwrap(), b"newer");
        assert_eq!(fs::read_to_string(&record).unwrap(), newer);

        let missing = root.path().join("other");
        let foreign = stamp(&missing).unwrap();
        fs::write(&foreign, b"local data").unwrap();
        assert!(install(&missing, b"current", true).is_err());
        assert_eq!(fs::read(foreign).unwrap(), b"local data");
        assert!(!missing.exists());
    }

    #[test]
    fn old_codex_location_is_shared_without_moving_or_duplicating_files() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path();
        let skills = Skills::new(home);
        let path = home
            .join(".agents")
            .join("skills")
            .join("ruxhop")
            .join("SKILL.md");
        assert!(skills.status().unwrap()["global"]["kind"] == "missing");
        assert!(!home.join(".agents").exists());
        install(&path, SKILL, false).unwrap();
        let v = skills.status().unwrap();
        assert_eq!(v["global"]["kind"], "current");
        assert_eq!(v["codex"]["kind"], "viaGlobal");
        assert_eq!(v["codex"]["path"], json!(path));
        assert_eq!(v["claude"]["kind"], "missing");
        for name in ["codex", "global"] {
            assert_eq!(skills.install(name).unwrap()["changed"], false);
        }
        assert!(!home.join(".codex").exists());
        assert_eq!(fs::read(path).unwrap(), SKILL);
    }

    #[test]
    fn independent_copies_and_conflicts_are_preserved() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path();
        let skills = Skills::new(home);
        for target in ["codex", "claude"] {
            assert_eq!(skills.install(target).unwrap()["changed"], true);
            let path = home.join(format!(".{target}/skills/ruxhop/SKILL.md"));
            assert_eq!(fs::read(path).unwrap(), SKILL);
        }
        assert!(!home.join(".agents").exists());
        let local = home.join(".codex/skills/ruxhop/SKILL.md");
        fs::write(&local, b"edited").unwrap();
        let global = home.join(".agents/skills/ruxhop/SKILL.md");
        install(&global, b"older", false).unwrap();
        assert_eq!(skills.status().unwrap()["global"]["kind"], "older");
        assert_eq!(skills.install("global").unwrap()["changed"], true);
        assert_eq!(skills.status().unwrap()["codex"]["kind"], "conflict");
        assert!(skills.install("codex").is_err());
        assert_eq!(fs::read(local).unwrap(), b"edited");
        assert!(skills.install("../bad").is_err());
        assert_eq!(fs::read(global).unwrap(), SKILL);
    }
}
