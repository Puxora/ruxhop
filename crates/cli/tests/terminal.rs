#![cfg(target_os = "linux")]

use ruxhop_core::Engine;
use serde_json::Value;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    process::{Command, Stdio},
    time::Duration,
};
use tempfile::TempDir;
use tokio::io::AsyncWriteExt;

struct Device(TempDir);
impl Device {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }
    fn command(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_ruxhop-cli"));
        c.current_dir(self.0.path())
            .env("HOME", self.0.path())
            .env("RUXHOP_HOME", self.0.path().join("state"))
            .arg("--json");
        c
    }
    fn call(&self, args: &[&str], code: i32) -> Value {
        let out = self.command().args(args).output().unwrap();
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert_eq!(
            out.status.code(),
            Some(code),
            "{args:?} {stdout} {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_str(&stdout).unwrap()
    }
}
impl Drop for Device {
    fn drop(&mut self) {
        if self.0.path().join("state/control.sock").exists() {
            let _ = self.command().arg("stop").output();
        }
    }
}

#[test]
fn skill_uses_only_home_and_preserves_existing_files() {
    let cli = Device::new();
    let home = cli.0.path();
    let global = home.join(".agents/skills/ruxhop/SKILL.md");
    assert_eq!(
        cli.call(&["skill", "status"], 0)["global"]["kind"],
        "missing"
    );
    assert!(!home.join(".agents").exists());
    let first = cli.call(&["skill"], 0);
    assert_eq!(first["path"], serde_json::json!(global));
    assert_eq!(first["changed"], true);
    assert_eq!(
        fs::read(&global).unwrap(),
        include_bytes!("../../../skills/ruxhop/SKILL.md")
    );
    assert_eq!(cli.call(&["skill", "global"], 0)["changed"], false);
    assert_eq!(cli.call(&["skill", "codex"], 0)["kind"], "viaGlobal");
    assert!(!home.join(".codex").exists());
    assert_eq!(cli.call(&["skill", "claude"], 0)["changed"], true);
    assert!(home.join(".claude/skills/ruxhop/SKILL.md").is_file());
    fs::write(&global, b"local edits").unwrap();
    assert_eq!(cli.call(&["skill"], 1)["error"], "skillConflict");
    assert_eq!(fs::read(global).unwrap(), b"local edits");
    assert_eq!(cli.call(&["skill", "../bad"], 2)["error"], "invalid");
    assert!(!home.join("state").exists());
    let other = Device::new();
    assert_eq!(other.call(&["skill", "codex"], 0)["changed"], true);
    assert!(
        other
            .0
            .path()
            .join(".codex/skills/ruxhop/SKILL.md")
            .is_file()
    );
    assert!(!other.0.path().join(".agents").exists());
}

#[test]
fn redirected_status_is_plain_and_has_a_local_row() {
    let cli = Device::new();
    let output = Command::new(env!("CARGO_BIN_EXE_ruxhop-cli"))
        .env("HOME", cli.0.path())
        .env("RUXHOP_HOME", cli.0.path().join("state"))
        .env("CLICOLOR_FORCE", "1")
        .env("LC_ALL", "zh_CN.UTF-8")
        .arg("status")
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("[本机]"));
    assert!(!stdout.contains('\x1b'));
    assert!(output.stderr.is_empty());
}

#[test]
fn same_identity_for_direct_and_daemon_commands() {
    let cli = Device::new();
    let a = cli.call(&[], 0);
    assert_eq!(a, cli.call(&["status"], 0));
    assert_eq!(a["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(a["config"]["auto-receive"], "selected");
    assert!(a.get("clipboard").is_none());
    cli.call(&["group", "create", "--name", "Server"], 0);
    cli.call(&["start"], 0);
    cli.call(&["start"], 0);
    assert_eq!(cli.call(&[], 0)["role"], "background");
    assert_eq!(cli.call(&["r"], 6)["error"], "busy");
    cli.call(&["c", "set", "name", "Lab"], 0);
    cli.call(&["config", "set", "max-size", "8MiB"], 0);
    cli.call(&["c", "set", "language", "en-US"], 0);
    cli.call(&["restart"], 0);
    let b = cli.call(&[], 0);
    assert_eq!(a["id"], b["id"]);
    assert_eq!(b["me"], "Lab");
    assert_eq!(b["config"]["max-size"], 8 << 20);
    assert_eq!(b["config"]["language"], "en-US");
    assert_eq!(cli.call(&["h"], 0)["history"], serde_json::json!([]));
    assert_eq!(cli.call(&["w"], 0)["jobs"], serde_json::json!([]));
    assert_eq!(cli.call(&["x"], 4)["error"], "noTransfers");
    assert_eq!(cli.call(&["status", "-a"], 0)["id"], b["id"]);
    cli.call(&["stop"], 0);
    assert_eq!(a["id"], cli.call(&[], 0)["id"]);
}

#[test]
fn key_is_private_and_never_silently_replaced() {
    let cli = Device::new();
    cli.call(&["group", "create"], 0);
    let key = cli.0.path().join("state/identity.key");
    assert_eq!(
        fs::metadata(&key).unwrap().permissions().mode() & 0o777,
        0o600
    );
    fs::write(&key, "broken").unwrap();
    assert_eq!(cli.call(&[], 1)["error"], "identity");
    assert_eq!(fs::read(&key).unwrap(), b"broken");
    fs::remove_file(&key).unwrap();
    assert_eq!(cli.call(&[], 1)["error"], "identity");
    assert!(!key.exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn pair_with_native_peer_and_enforce_auto_receive() {
    let cli = Device::new();
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let owner = Engine::open(
        ruxhop_core::new_secret(),
        d.join("data"),
        d.join("inbox"),
        false,
    )
    .await
    .unwrap();
    owner.create("Owner", "desktop").unwrap();
    owner.invite().unwrap();
    let ticket = owner.view()["invite"]["ticket"]
        .as_str()
        .unwrap()
        .to_string();
    if ruxhop_wire::Ticket::decode(&ticket)
        .unwrap()
        .hints
        .is_empty()
    {
        eprintln!("LAN pairing requires a private IPv4 interface");
        owner.close().await;
        return;
    }
    cli.call(&["start"], 0);
    let mut child = tokio::process::Command::from(cli.command())
        .args(["group", "join", "--stdin", "--name", "Test"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(format!("{ticket}\n").as_bytes())
        .await
        .unwrap();
    let pending = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let v = owner.view();
            if v["requests"][0]["type"] == "join" {
                break v["requests"][0].clone();
            }
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
    })
    .await
    .unwrap();
    let approval = pending["id"].as_str().unwrap();
    let mut stderr = tokio::io::BufReader::new(child.stderr.take().unwrap());
    let mut code = String::new();
    tokio::time::timeout(
        Duration::from_secs(5),
        tokio::io::AsyncBufReadExt::read_line(&mut stderr, &mut code),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(code.contains(pending["code"].as_str().unwrap()));
    owner.answer(approval, true).unwrap();
    assert!(
        tokio::time::timeout(Duration::from_secs(10), child.wait())
            .await
            .unwrap()
            .unwrap()
            .success()
    );
    let peer = cli.call(&[], 0)["id"].as_str().unwrap().to_owned();
    let src = d.join("file.bin");
    fs::write(&src, b"Linux test").unwrap();
    let offer = || owner.send(&peer, &src, "saved.bin");
    let reason = |err: anyhow::Error| Engine::public_error(&err);
    assert_eq!(reason(offer().await.unwrap_err()), "notAllowed");
    let refusal = cli.call(&["history"], 0)["history"][0].clone();
    assert_eq!(refusal["status"], "denied");
    assert_eq!(refusal["incoming"], true);
    assert_eq!(refusal["error"], "notAllowed");
    assert_eq!(refusal["done"], 0);
    let received = cli.0.path().join("RuxHop/saved.bin");
    assert!(!received.exists());
    cli.call(&["c", "allow", &owner.id()[..8]], 0);
    offer().await.unwrap();
    assert_eq!(fs::read(&received).unwrap(), b"Linux test");
    let receipt = cli.call(&["s", "Owner", "RuxHop/saved.bin"], 0);
    assert_eq!(receipt["file"], "saved.bin");
    assert_eq!(receipt["size"], 10);
    assert_eq!(
        fs::read(owner.inbox().join("saved.bin")).unwrap(),
        b"Linux test"
    );
    let queued = cli.call(
        &["send", "RuxHop/saved.bin", "--to", "Owner", "--detach"],
        0,
    );
    assert_eq!(queued["status"], "queued");
    let id = queued["taskId"].as_str().unwrap();
    let result = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let task = cli.call(&["task", id], 0);
            if task["running"] == false {
                break task;
            }
            tokio::time::sleep(Duration::from_millis(80)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(result["status"], "completed", "{result}");
    assert_eq!(result["sentBytes"], 10);
    assert_eq!(cli.call(&["history"], 0)["tasks"][0]["taskId"], id);
    assert_eq!(
        fs::read(owner.inbox().join("saved (1).bin")).unwrap(),
        b"Linux test"
    );
    assert_eq!(
        cli.call(&["task", "task-missing"], 4)["error"],
        "taskMissing"
    );
    for (policy, expected) in [("off", "receiveOff"), ("manual", "manualOnly")] {
        cli.call(&["c", "set", "auto-receive", policy], 0);
        assert_eq!(reason(offer().await.unwrap_err()), expected);
    }
    cli.call(&["c", "set", "auto-receive", "all"], 0);
    assert_eq!(cli.call(&["c", "deny", "Owner"], 1)["error"], "allow");
    cli.call(&["c", "set", "auto-receive", "selected"], 0);
    cli.call(&["c", "set", "max-size", "4"], 0);
    assert_eq!(reason(offer().await.unwrap_err()), "tooLarge");
    cli.call(&["c", "set", "max-size", "1MiB"], 0);
    cli.call(&["c", "set", "min-free", "999999GiB"], 0);
    assert_eq!(reason(offer().await.unwrap_err()), "noSpace");
    cli.call(&["stop"], 0);
    owner.close().await;
}
