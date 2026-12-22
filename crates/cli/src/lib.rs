mod common;
#[cfg(not(target_os = "linux"))]
mod desktop;
mod targets;
#[cfg(not(target_os = "linux"))]
use desktop as host;
#[cfg(not(target_os = "linux"))]
use desktop as settings;
#[cfg(not(target_os = "linux"))]
use desktop as commands;
#[cfg(not(target_os = "linux"))]
use desktop as preferences;

mod activity;
mod args;
#[cfg(target_os = "linux")]
mod commands;
mod dashboard;
#[cfg(target_os = "linux")]
mod host;
#[cfg(any(target_os = "linux", test))]
mod invite_qr;
#[cfg(target_os = "linux")]
mod preferences;
mod progress;
mod send;
#[cfg(target_os = "linux")]
mod service;
#[cfg(target_os = "linux")]
mod settings;
#[cfg(target_os = "linux")]
mod skill;
mod status;
mod terminal;
mod ui;

use anyhow::{Result, bail};
use args::{Action, Options};
use clap::Parser;
use host::{Call, Client};
use serde_json::{Value, json};
use settings::{Language, Paths};
use std::process::ExitCode;
use ui::{safe, text};
#[cfg(target_os = "linux")]
use {settings::Role, std::time::Duration};

pub async fn run() -> ExitCode {
    // Set before creating any identity, download or IPC files.
    #[cfg(unix)]
    unsafe {
        libc::umask(0o077);
    }
    let term = terminal::Screen::out();
    if !term.color {
        console::set_colors_enabled(false);
        console::set_colors_enabled_stderr(false);
    }
    let options = match Options::try_parse() {
        Ok(args) => args,
        Err(e) if e.use_stderr() && std::env::args_os().any(|v| v == "--json") => {
            println!("{}", json!({"success":false,"error":"invalid","exit":2}));
            return ExitCode::from(2);
        }
        Err(e) => e.exit(),
    };
    let mut lang = Language::detect();
    let machine = options.json;
    let action = options.action.unwrap_or(Action::Status { all: false });
    ExitCode::from(match drive(action, machine, &mut lang).await {
        Ok(n) => n,
        Err(err) => ui::failure(lang, machine, &err),
    })
}

async fn drive(action: Action, machine: bool, language: &mut Language) -> Result<u8> {
    #[cfg(target_os = "linux")]
    if let Action::Skill { target } = &action {
        // Skill installation is independent of the transfer identity and daemon.
        return skill::run(target, machine, *language);
    }
    #[cfg(not(target_os = "linux"))]
    let paths = Paths::load()?;
    #[cfg(target_os = "linux")]
    let paths = {
        let mut paths = Paths::load()?;
        if let Action::Daemon { state: Some(root) } = &action {
            paths.root = root.clone();
            paths.socket = root.join("control.sock");
        }
        paths.prepare()?;
        *language = paths.read()?.language;
        paths
    };
    let lang = *language;
    match action {
        #[cfg(target_os = "linux")]
        Action::Daemon { .. } => service::serve(paths, Role::Background, None, lang, false).await?,
        #[cfg(target_os = "linux")]
        Action::Receive { dir } => {
            let dir = dir.map(std::path::absolute).transpose()?;
            service::serve(paths, Role::Foreground, dir, lang, machine).await?;
        }
        #[cfg(target_os = "linux")]
        Action::Start | Action::Stop | Action::Restart => {
            let op = match action {
                Action::Start => "start",
                Action::Stop => "stop",
                _ => "restart",
            };
            let val = service::manage(&paths, op).await?;
            if machine {
                output(val);
            } else if op == "stop" {
                println!(
                    "{} {}",
                    terminal::Screen::out().paint(terminal::Tone::Warning, "○"),
                    lang.t("后台接收已停止", "Receiver stopped")
                );
            } else {
                println!(
                    "{}  {}",
                    terminal::Screen::out().paint(
                        terminal::Tone::Good,
                        lang.t("● 后台接收已运行", "● Receiver running")
                    ),
                    safe(&paths.read()?.receive_dir.display().to_string())
                );
            }
        }
        Action::Update => {
            let mut update = ruxhop_client::update::check_latest().await?;
            // The desktop updater may have selected a GUI package from this release.
            update.as_object_mut().unwrap().remove("downloadUrl");
            if machine {
                output(update);
            } else if update["available"] == true {
                println!(
                    "{}  v{}  {}",
                    lang.t("有新版本", "Update available"),
                    safe(text(&update["latest"])),
                    safe(text(&update["url"]))
                );
            } else {
                println!(
                    "{}  v{}",
                    lang.t("未发现更新", "No updates found"),
                    env!("CARGO_PKG_VERSION")
                );
            }
        }
        Action::History | Action::Watch if !machine && ui::interactive() => {
            let live_only = matches!(action, Action::Watch);
            tokio::select! {
                result = dashboard::run(&paths, lang, live_only) => result?,
                _ = tokio::signal::ctrl_c() => {}
            }
        }
        other => {
            let client = Client::open(&paths).await?;
            #[cfg(target_os = "linux")]
            let setup = matches!(&other, Action::Login(args) if !args.password_stdin && !args.grant_stdin)
                && ui::interactive()
                && !machine;
            let operation = async {
                let code = execute(&client, &paths, other, lang, machine).await?;
                #[cfg(target_os = "linux")]
                let configure = setup && preferences::first_login(&client, lang).await?;
                #[cfg(not(target_os = "linux"))]
                let configure = false;
                Ok::<_, anyhow::Error>((code, configure))
            };
            let outcome = tokio::select! {
                r=operation=>r,
                _=tokio::signal::ctrl_c()=>Err(anyhow::anyhow!("cancelled"))
            };
            client.close().await;
            let (code, _configure) = outcome?;
            #[cfg(target_os = "linux")]
            if _configure {
                drop(client);
                preferences::offer_service(&paths, lang).await?;
            }
            return Ok(code);
        }
    }
    Ok(0)
}

fn output(mut data: Value) {
    data["success"] = json!(true);
    println!("{data}");
}

async fn execute(
    client: &Client,
    paths: &Paths,
    action: Action,
    lang: Language,
    machine: bool,
) -> Result<u8> {
    if let Action::Task { id } = action {
        let report = client.call(Call::Task(id)).await?;
        if machine {
            output(report);
        } else {
            activity::task(lang, &report);
        }
        return Ok(0);
    }
    if let Action::Cancel {
        id: Some(id),
        file,
        yes,
    } = &action
        && (id.starts_with("task-") || (cfg!(not(target_os = "linux")) && *yes && id.len() >= 16))
    {
        anyhow::ensure!(!id.starts_with("task-") || !file, "invalid");
        anyhow::ensure!(!machine || *yes, "terminal");
        anyhow::ensure!(
            *yes || ui::confirm(&format!(
                "{}  {}",
                lang.t("取消整个任务？", "Cancel this task?"),
                safe(id)
            ))?,
            "cancelled"
        );
        let receipt = client
            .call(Call::Cancel {
                id: id.clone(),
                whole: !*file,
            })
            .await?;
        if machine {
            output(receipt);
        } else {
            println!("{}", lang.t("已请求取消传输", "Cancellation requested"));
        }
        return Ok(0);
    }
    #[cfg(target_os = "linux")]
    let mut view = client.call(Call::View).await?;
    #[cfg(not(target_os = "linux"))]
    let mut view = match &action {
        Action::Send { .. } => client.call(Call::Recipients { manage: false }).await?,
        Action::Config {
            action: Some(args::ConfigAction::Allow { .. } | args::ConfigAction::Deny { .. }),
        } => client.call(Call::Recipients { manage: true }).await?,
        _ => client.call(Call::View).await?,
    };
    #[cfg(target_os = "linux")]
    if matches!(client, Client::Local(_))
        && matches!(action, Action::Status { .. } | Action::Send { .. })
        && (!targets::devices(&view)?.is_empty() || !view["center"].is_null())
    {
        for _ in 0..10 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            view = client.call(Call::View).await?;
            if !targets::devices(&view)?.is_empty()
                && targets::devices(&view)?.iter().all(|d| d["online"] == true)
            {
                break;
            }
        }
    }
    let (result, message) = match action {
        Action::Status { all } => {
            if !machine {
                progress::sample_active(client, &mut view).await?;
                println!(
                    "{}",
                    status::render(terminal::Screen::out(), lang, &view, all)
                );
            }
            let obj = view.as_object_mut().unwrap();
            obj.retain(|k, _| {
                matches!(
                    k.as_str(),
                    "id" | "me"
                        | "owner"
                        | "internet"
                        | "devices"
                        | "inbox"
                        | "config"
                        | "role"
                        | "center"
                        | "revoked"
                        | "jobs"
                        | "tasks"
                        | "hostVersion"
                        | "canDetach"
                )
            });
            view["version"] = json!(env!("CARGO_PKG_VERSION"));
            (view, "")
        }
        #[cfg(target_os = "linux")]
        Action::Login(args) => {
            let message = if ui::interactive() && !args.password_stdin && !args.grant_stdin {
                ""
            } else {
                lang.t("登录成功", "Signed in")
            };
            (
                commands::login(client, args, &view, lang, machine).await?,
                message,
            )
        }
        #[cfg(target_os = "linux")]
        Action::Logout => (
            client.call(Call::Logout).await?,
            lang.t("已退出设备中心", "Signed out"),
        ),
        #[cfg(target_os = "linux")]
        Action::Group { action } => (
            commands::group(client, action, &view, lang, machine).await?,
            lang.t("设备组已更新", "Group updated"),
        ),
        Action::Config { action } => {
            #[cfg(target_os = "linux")]
            if action.is_none() && !machine && ui::interactive() {
                preferences::menu(paths, client).await?;
                return Ok(0);
            }
            let settings = commands::config(
                paths,
                client,
                action.unwrap_or(args::ConfigAction::List),
                &view,
            )
            .await?;
            if !machine {
                preferences::list(lang, &settings);
            }
            (settings, "")
        }
        Action::Cancel { id, file, yes } => (
            activity::cancel(client, &view, lang, id.as_deref(), file, yes, machine).await?,
            lang.t("已请求取消传输", "Cancellation requested"),
        ),
        Action::Watch => {
            if !machine {
                progress::sample_active(client, &mut view).await?;
                println!(
                    "{}",
                    activity::snapshot(terminal::Screen::out(), lang, &view)
                );
            }
            (json!({"jobs":view["jobs"],"tasks":view["tasks"]}), "")
        }
        Action::History => {
            if !machine {
                if view["jobs"].as_array().is_some_and(|jobs| !jobs.is_empty()) {
                    println!(
                        "{}",
                        activity::snapshot(terminal::Screen::out(), lang, &view)
                    );
                }
                println!("{}", status::history(terminal::Screen::out(), lang, &view));
            }
            (
                json!({"history":view["recent"],"tasks":view["taskHistory"]}),
                "",
            )
        }
        Action::Send { items, to, detach } => {
            let operation = send::send(client, paths, (items, to, detach), &view, machine, lang);
            #[cfg(not(target_os = "linux"))]
            let (result, exit) = operation.await?;
            #[cfg(target_os = "linux")]
            let (result, exit) = if let Client::Local(host) = client {
                let controls = service::Controls::open(paths)?;
                tokio::pin!(operation);
                loop {
                    tokio::select! {
                        result = &mut operation => break result?,
                        request = controls.accept(host, true) => request?,
                    }
                }
            } else {
                operation.await?
            };
            if machine {
                println!("{result}");
            }
            return Ok(exit);
        }
        _ => bail!("invalid"),
    };
    if machine {
        output(result);
    } else if !message.is_empty() {
        println!(
            "{} {message}",
            terminal::Screen::out().paint(terminal::Tone::Good, "✓")
        );
    }
    Ok(0)
}
