//! Per-user desktop automation. CLI setup never grants control permissions.
#[cfg(any(target_os = "macos", test))]
mod shell;
#[cfg(windows)]
mod windows;

use anyhow::{Context, Result, bail};
use directories::BaseDirs;
use ruxhop_client::desktop::{DesktopHost, Policy};
use ruxhop_client::installation::{SKILL_TARGETS, Skills, export_skill, install};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

const CLI: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/cli.bin"));

fn cli_path(dirs: &BaseDirs) -> PathBuf {
    #[cfg(windows)]
    {
        dirs.data_local_dir()
            .join("RuxHop")
            .join("bin")
            .join("ruxhop.exe")
    }
    #[cfg(target_os = "macos")]
    {
        dirs.home_dir().join(".local/bin/ruxhop")
    }
}

fn deploy(path: &Path, bytes: &[u8], register: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    install(path, bytes, true)?;
    register(path.parent().context("file")?).context("path")
}

fn provision() -> Result<()> {
    let dirs = BaseDirs::new().context("home")?;
    deploy(&cli_path(&dirs), CLI, |bin| {
        #[cfg(windows)]
        {
            windows::register(bin)
        }
        #[cfg(target_os = "macos")]
        shell::register(
            dirs.home_dir(),
            bin,
            &std::env::var("SHELL").unwrap_or_default(),
            &std::env::var_os("PATH").unwrap_or_default(),
        )
    })
}

fn issue(error: anyhow::Error) -> &'static str {
    match error.to_string().as_str() {
        "unavailable" => "unavailable",
        "conflict" => "conflict",
        "newer" => "newer",
        "path" => "path",
        _ => "failed",
    }
}

// Startup, settings and retries share a single attempt, including its failure.
// Only blocking workers call this, never Tauri's event loop or the IPC server.
#[derive(Default)]
struct Setup(Mutex<Option<Result<(), &'static str>>>);

impl Setup {
    fn run(&self, retry: bool, setup: impl FnOnce() -> Result<()>) -> Option<&'static str> {
        let mut result = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if retry && matches!(*result, Some(Err(_))) {
            *result = None;
        }
        result.get_or_insert_with(|| setup().map_err(issue)).err()
    }
}

pub struct Automation {
    host: Arc<DesktopHost>,
    setup: Setup,
}

impl Automation {
    pub fn start(host: Arc<DesktopHost>) -> Arc<Self> {
        let automation = Arc::new(Self {
            host: host.clone(),
            setup: Setup::default(),
        });
        let worker = automation.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let _ = worker.setup.run(false, provision);
        });
        tauri::async_runtime::spawn(async move {
            if let Err(err) = host.run().await {
                eprintln!("RuxHop CLI unavailable: {err}");
            }
        });
        automation
    }
}

fn perform(automation: &Automation, args: Value, export: Option<PathBuf>) -> Result<Value> {
    let dirs = BaseDirs::new().context("home")?;
    let host = &automation.host;
    let skills = Skills::new(dirs.home_dir());
    let retry = args["action"] == "retry";
    match args["action"].as_str() {
        Some("status" | "retry") => {}
        Some("policy") => {
            host.set_policy(serde_json::from_value::<Policy>(args["policy"].clone())?)?
        }
        Some(target) if SKILL_TARGETS.contains(&target) => {
            skills.install(target)?;
        }
        Some("export") => {
            if let Some(dir) = export {
                export_skill(&dir)?;
            } else {
                return Ok(json!({"cancelled":true}));
            }
        }
        _ => bail!("invalid"),
    };
    let mut result = skills.status()?;
    result["cliIssue"] = json!(automation.setup.run(retry, provision));
    result["path"] = json!(cli_path(&dirs));
    result["policy"] = json!(host.policy());
    Ok(result)
}

pub async fn handle(automation: Arc<Automation>, args: Value) -> Result<Value> {
    let export = if args["action"] == "export" {
        rfd::AsyncFileDialog::new()
            .pick_folder()
            .await
            .map(|file| file.path().to_owned())
    } else {
        None
    };
    let result =
        tauri::async_runtime::spawn_blocking(move || perform(&automation, args, export)).await?;
    Ok(result.unwrap_or_else(|e| json!({"error":issue(e)})))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn setup_only_runs_once_even_when_the_settings_panel_opens_early() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let setup = Setup::default();
        let calls = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    assert_eq!(
                        setup.run(false, || {
                            calls.fetch_add(1, Ordering::Relaxed);
                            Ok(())
                        }),
                        None
                    );
                });
            }
        });
        assert_eq!(calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn registration_failure_is_retried_without_changing_files_or_permissions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bin").join("ruxhop");
        let setup = Setup::default();
        assert!(!Policy::default().enabled);
        assert_eq!(
            setup.run(false, || deploy(&path, b"test", |_| bail!("denied"))),
            Some("path")
        );
        let installed = path.metadata().unwrap().modified().unwrap();
        assert_eq!(
            setup.run(false, || panic!("status must not retry")),
            Some("path")
        );
        assert_eq!(
            setup.run(true, || deploy(&path, b"test", |bin| {
                assert_eq!(bin, path.parent().unwrap());
                Ok(())
            })),
            None
        );
        assert_eq!(path.metadata().unwrap().modified().unwrap(), installed);
        assert_eq!(std::fs::read(&path).unwrap(), b"test");
        assert!(!dir.path().join("automation.json").exists());
    }

    #[test]
    fn startup_updates_managed_cli_and_never_registers_conflicting_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("ruxhop");
        let setup = |bytes: &[u8]| deploy(&file, bytes, |_| Ok(()));
        setup(b"old").unwrap();
        setup(b"new").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"new");
        std::fs::write(&file, b"local").unwrap();
        for (bytes, expected) in [(&b"next"[..], "conflict"), (&b""[..], "unavailable")] {
            assert_eq!(
                issue(deploy(&file, bytes, |_| panic!("unsafe registration")).unwrap_err()),
                expected
            );
            assert_eq!(std::fs::read(&file).unwrap(), b"local");
        }
    }

    #[cfg(windows)]
    #[test]
    fn busy_executable_survives_failed_replacement_then_retries() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ruxhop.exe");
        install(&path, b"old", true).unwrap();
        let setup = Setup::default();
        let upgrade = || deploy(&path, b"new", |_| Ok(()));
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&path)
            .unwrap();
        assert_eq!(setup.run(false, upgrade), Some("failed"));
        assert_eq!(std::fs::read(&path).unwrap(), b"old");
        drop(lock);
        assert_eq!(setup.run(true, upgrade), None);
        assert_eq!(std::fs::read(path).unwrap(), b"new");
    }

    #[test]
    fn embedded_cli_runs_from_an_isolated_installation() {
        if CLI.is_empty() {
            assert!(
                std::env::var_os("RUXHOP_TEST_BUNDLED_CLI").is_none(),
                "desktop build did not embed the CLI"
            );
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(if cfg!(windows) {
            "ruxhop.exe"
        } else {
            "ruxhop"
        });
        deploy(&file, CLI, |bin| {
            assert_eq!(bin, folder.path());
            Ok(())
        })
        .unwrap();
        let version = std::process::Command::new(&file)
            .arg("--version")
            .output()
            .unwrap();
        assert!(version.status.success());
        assert_eq!(
            String::from_utf8_lossy(&version.stdout).trim(),
            format!("ruxhop {}", env!("CARGO_PKG_VERSION"))
        );
        let invalid = std::process::Command::new(&file)
            .args(["login", "--json"])
            .output()
            .unwrap();
        assert_eq!(invalid.status.code(), Some(2));
        let json: Value = serde_json::from_slice(&invalid.stdout).unwrap();
        assert_eq!(json["error"], "invalid");
    }
}
