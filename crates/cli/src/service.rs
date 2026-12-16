use crate::{
    host::{Call, Client, Host, connect},
    settings::{Language, Paths, Role},
    ui,
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    os::unix::{
        fs::{FileTypeExt, PermissionsExt},
        process::CommandExt,
    },
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};
use tokio::{
    net::UnixListener,
    signal::unix::{SignalKind, signal},
    time::sleep,
};

const UNIT: &str = "ruxhop.service";
const SIGNATURE: &str = "# Managed by RuxHop CLI";

fn systemctl(args: &[&str]) -> bool {
    Command::new("systemctl")
        .arg("--user")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn managed(paths: &Paths) -> bool {
    !paths.custom && systemctl(&["show-environment"])
}

pub fn enabled(paths: &Paths) -> bool {
    !paths.custom && systemctl(&["is-enabled", "--quiet", UNIT])
}

fn quote(value: &str) -> Result<String> {
    ensure!(!value.chars().any(char::is_control), "service");
    Ok(format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('%', "%%")
            .replace('$', "$$")
    ))
}

fn setup(paths: &Paths) -> Result<()> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| paths.home.join(".config"));
    let dir = base.join("systemd/user");
    fs::create_dir_all(&dir)?;
    let dest = dir.join(UNIT);
    if dest.try_exists()? {
        ensure!(
            !dest.is_symlink() && fs::read_to_string(&dest)?.starts_with(SIGNATURE),
            "service"
        );
    }
    let bin = std::env::current_exe()?;
    let exe = quote(bin.to_str().context("file")?)?;
    let root = quote(paths.root.to_str().context("home")?)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    writeln!(
        tmp,
        "{SIGNATURE}
[Unit]
Description=RuxHop file receiver

[Service]
Type=simple
ExecStart={exe} daemon --state {root}
Restart=on-failure
RestartSec=5
UMask=0077
NoNewPrivileges=yes

[Install]
WantedBy=default.target"
    )?;
    tmp.as_file().sync_all()?;
    tmp.persist(dest)?;
    ensure!(systemctl(&["daemon-reload"]), "service");
    Ok(())
}

pub fn autostart(paths: &Paths, on: bool) -> Result<()> {
    ensure!(managed(paths), "noService");
    setup(paths)?;
    ensure!(
        systemctl(&[if on { "enable" } else { "disable" }, UNIT]),
        "service"
    );
    Ok(())
}

async fn running(paths: &Paths) -> Result<bool> {
    if connect(&paths.socket).await?.is_none() {
        return Ok(false);
    }
    let view = Client::Remote(paths.socket.clone())
        .call(Call::View)
        .await?;
    ensure!(view["role"] == "background", "foreground");
    Ok(true)
}

async fn wait(paths: &Paths, on: bool) -> Result<()> {
    for _ in 0..100 {
        sleep(Duration::from_millis(100)).await;
        if running(paths).await.unwrap_or(!on) == on && (on || paths.acquire().is_ok()) {
            return Ok(());
        }
    }
    bail!("service")
}

async fn start(paths: &Paths) -> Result<&'static str> {
    // Verify local identity before starting a supervised service that may restart.
    {
        let _lock = paths.acquire()?;
        paths.key()?;
    }
    let backend = if managed(paths) {
        setup(paths)?;
        ensure!(systemctl(&["start", UNIT]), "service");
        "systemd"
    } else {
        let mut cmd = Command::new(std::env::current_exe()?);
        cmd.arg("daemon")
            .current_dir(&paths.home)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // SAFETY: setsid is async-signal-safe and no captured memory is touched.
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = cmd.spawn().context("service")?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        "detached"
    };
    wait(paths, true).await?;
    Ok(backend)
}

pub async fn manage(paths: &Paths, action: &str) -> Result<Value> {
    paths.prepare()?;
    let active = running(paths).await?;
    if active && action != "start" {
        Client::Remote(paths.socket.clone())
            .call(Call::Stop)
            .await?;
        wait(paths, false).await?;
    }
    if action == "stop" {
        return Ok(json!({"running":false}));
    }
    let backend = if action == "start" && active {
        "running"
    } else {
        start(paths).await?
    };
    Ok(json!({"running":true,"backend":backend}))
}

pub struct Controls {
    listener: UnixListener,
    path: PathBuf,
    permits: std::sync::Arc<tokio::sync::Semaphore>,
}

impl Controls {
    pub fn open(paths: &Paths) -> Result<Self> {
        if let Ok(meta) = paths.socket.symlink_metadata() {
            ensure!(meta.file_type().is_socket(), "service");
            fs::remove_file(&paths.socket)?;
        }
        let listener = UnixListener::bind(&paths.socket)?;
        fs::set_permissions(&paths.socket, fs::Permissions::from_mode(0o600))?;
        Ok(Self {
            listener,
            path: paths.socket.clone(),
            permits: std::sync::Arc::new(tokio::sync::Semaphore::new(24)),
        })
    }

    pub async fn accept(&self, host: &std::sync::Arc<Host>, observer: bool) -> Result<()> {
        let (stream, _) = self.listener.accept().await?;
        if stream.peer_cred()?.uid() == rustix::process::geteuid().as_raw()
            && let Ok(permit) = self.permits.clone().try_acquire_owned()
        {
            let h = host.clone();
            tokio::spawn(async move {
                let _guard = permit;
                let _ = h.serve(stream, observer).await;
            });
        }
        Ok(())
    }
}

impl Drop for Controls {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub async fn serve(
    paths: Paths,
    role: Role,
    dir: Option<PathBuf>,
    lang: Language,
    json_mode: bool,
) -> Result<()> {
    let host = Host::open(paths.clone(), role, dir).await?;
    let controls = Controls::open(&paths)?;
    let mut term = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let watching = async {
        if role == Role::Foreground {
            receive(&host, lang, json_mode).await
        } else {
            std::future::pending::<Result<()>>().await
        }
    };
    tokio::pin!(watching);
    let result = loop {
        tokio::select! {
            _ = term.recv() => break Ok(()),
            _ = interrupt.recv() => break Ok(()),
            _ = host.shutdown.notified() => break Ok(()),
            result = &mut watching => break result,
            res = controls.accept(&host, false) => res?,
        }
    };
    drop(controls);
    host.close().await;
    result
}

async fn receive(host: &Host, lang: Language, json_mode: bool) -> Result<()> {
    let first = host.view().await;
    let inbox = ui::text(&first["inbox"]);
    if json_mode {
        println!("{}", json!({"event":"listening","inbox":inbox}));
    } else {
        let t = crate::terminal::Screen::out();
        println!("{}", t.section(lang.t("等待接收", "Listening"), "Ctrl+C"));
        println!("{}", t.field(lang.t("接收目录", "Inbox"), ui::safe(inbox)));
    }
    let mut receipts = host.subscribe().await;
    let mut bar = crate::progress::Progress::default();
    loop {
        let view = host.view().await;
        if let Some(p) = view["requests"]
            .as_array()
            .and_then(|rs| rs.iter().find(|r| r["type"] == "offer"))
        {
            bar.clear();
            let id = ui::text(&p["id"]).to_string();
            let question = format!(
                "{}  {} ({}) → {}  {}",
                lang.t("是否接收？", "Accept?"),
                ui::safe(ui::text(&p["name"])),
                ui::short(ui::text(&p["peer"])),
                ui::safe(ui::text(&p["file"])),
                ui::size(p["size"].as_u64().unwrap_or_default())
            );
            let yes = if !json_mode && ui::interactive() {
                let (tx, rx) = tokio::sync::oneshot::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(ui::confirm(&question).unwrap_or(false));
                });
                rx.await.unwrap_or(false)
            } else {
                false
            };
            let _ = host.answer(&id, yes).await;
        }
        if !json_mode
            && let Some(job) = view["jobs"]
                .as_array()
                .and_then(|jobs| jobs.iter().find(|j| j["incoming"] == true))
        {
            let link = view["devices"]
                .as_array()
                .and_then(|ds| ds.iter().find(|d| d["id"] == job["peer"]))
                .map(|d| &d["link"])
                .unwrap_or(&Value::Null);
            bar.show(
                lang,
                job,
                &crate::status::peer_name(&view, ui::text(&job["peer"])),
                link,
            );
        }
        tokio::select! {
            _ = sleep(Duration::from_millis(200)) => {}
            event = receipts.recv() => match event {
                Ok(job) if !job.is_null() => {
                    bar.clear();
                    if json_mode {
                        println!("{}",json!({"event":"received","job":job}));
                    } else {
                        let peer = crate::status::peer_name(&view,ui::text(&job["peer"]));
                        let t = crate::terminal::Screen::out();
                        let label = t.paint(if job["status"]=="done" {crate::terminal::Tone::Good} else {crate::terminal::Tone::Bad},ui::phase(lang,&job));
                        println!("{}",t.line(format!("↓ {label}  {peer}  {}  {}",ui::safe(ui::text(&job["name"])),ui::size(job["size"].as_u64().unwrap_or_default()))));
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return Ok(()),
                _ => {}
            }
        }
    }
}
