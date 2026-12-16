#![cfg(target_os = "linux")]

mod activity;
mod args;
mod commands;
mod dashboard;
mod host;
mod preferences;
mod progress;
mod send;
mod service;
mod settings;
mod status;
mod terminal;
mod ui;

use anyhow::{Result, bail};
use args::{Action, Options};
use clap::Parser;
use host::{Call, Client};
use serde_json::{Value, json};
use settings::{Language, Paths, Role};
use std::{process::ExitCode, time::Duration};
use ui::{safe, text};

pub async fn run() -> ExitCode {
    // Set before creating any identity, download or IPC files.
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
    let result = async {
        let mut paths = Paths::load()?;
        if let Action::Daemon { state: Some(root) } = &action {
            paths.root = root.clone();
            paths.socket = root.join("control.sock");
        }
        paths.prepare()?;
        lang = paths.read()?.language;
        match action {
            Action::Daemon { .. } => {
                service::serve(paths, Role::Background, None, lang, false).await?
            }
            Action::Receive { dir } => {
                let dir = dir.map(std::path::absolute).transpose()?;
                service::serve(paths, Role::Foreground, dir, lang, machine).await?;
            }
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
                    println!("{} {}",terminal::Screen::out().paint(terminal::Tone::Warning,"○"),lang.t("后台接收已停止", "Receiver stopped"));
                } else {
                    println!(
                        "{}  {}",
                        terminal::Screen::out().paint(terminal::Tone::Good,lang.t("● 后台接收已运行", "● Receiver running")),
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
                let setup = matches!(&other, Action::Login(args) if !args.password_stdin && !args.grant_stdin)
                    && ui::interactive() && !machine;
                let outcome = tokio::select! {
                    r=async {
                        let code = execute(&client,&paths,other,lang,machine).await?;
                        let configure = setup && preferences::first_login(&client,lang).await?;
                        Ok::<_,anyhow::Error>((code,configure))
                    }=>r,
                    _=tokio::signal::ctrl_c()=>Err(anyhow::anyhow!("cancelled"))
                };
                client.close().await;
                drop(client);
                let (code,configure) = outcome?;
                if configure {
                    preferences::offer_service(&paths,lang).await?;
                }
                return Ok(code);
            }
        }
        Ok(0)
    }
    .await;
    ExitCode::from(match result {
        Ok(n) => n,
        Err(err) => ui::failure(lang, machine, &err),
    })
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
    let mut view = client.call(Call::View).await?;
    if matches!(client, Client::Local(_))
        && matches!(action, Action::Status { .. } | Action::Send { .. })
        && (!commands::devices(&view)?.is_empty() || !view["center"].is_null())
    {
        for _ in 0..10 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            view = client.call(Call::View).await?;
            if !commands::devices(&view)?.is_empty()
                && commands::devices(&view)?
                    .iter()
                    .all(|d| d["online"] == true)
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
                )
            });
            view["version"] = json!(env!("CARGO_PKG_VERSION"));
            (view, "")
        }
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
        Action::Logout => (
            client.call(Call::Logout).await?,
            lang.t("已退出设备中心", "Signed out"),
        ),
        Action::Group { action } => (
            commands::group(client, action, &view, lang, machine).await?,
            lang.t("设备组已更新", "Group updated"),
        ),
        Action::Config { action } => {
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
            (json!({"jobs":view["jobs"]}), "")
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
            (json!({"history":view["recent"]}), "")
        }
        Action::Send { items, to } => {
            let operation = send::send(client, paths, items, to, &view, machine, lang);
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
