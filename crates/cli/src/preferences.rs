use crate::{
    args::ConfigAction,
    commands,
    host::{Call, Client},
    service,
    settings::{Language, Mode, Paths},
    status,
    terminal::{Screen, Tone::*, cell, feedback},
    ui::{self, safe, short, text},
};
use anyhow::{Result, ensure};
use dialoguer::{MultiSelect, theme::ColorfulTheme};
use serde_json::{Value, json};

pub fn labels(l: Language, peers: &[&Value]) -> Vec<String> {
    let t = Screen::err();
    let columns = t.width.saturating_sub(28).clamp(7, 32);
    let row = Screen {
        width: t.width.saturating_sub(5).max(1),
        ..t
    };
    peers
        .iter()
        .map(|d| {
            let state = if d["online"] == true {
                t.paint(Good, l.t("● 在线", "● Online"))
            } else {
                t.paint(Quiet, l.t("○ 离线", "○ Offline"))
            };
            row.line(format!(
                "{}  {}  {state}",
                t.paint(Id, short(text(&d["id"]))),
                cell(text(&d["name"]), columns)
            ))
        })
        .collect()
}

fn choose_senders(l: Language, v: &Value) -> Result<Option<Vec<String>>> {
    let t = Screen::err();
    let peers: Vec<_> = status::sorted(v)
        .into_iter()
        .filter(|d| status::eligible(d))
        .collect();
    if peers.is_empty() {
        feedback(
            Warning,
            l.t(
                "暂无可授权的设备，稍后用 ruxhop config 添加",
                "No eligible devices. Use ruxhop config later.",
            ),
        );
        return Ok(Some(vec![]));
    }
    let defaults: Vec<_> = peers.iter().map(|d| d["auto"] == true).collect();
    let theme = ColorfulTheme::default();
    let labels = labels(l, &peers);
    eprintln!(
        "{}",
        t.paint(
            Quiet,
            l.t(
                "  ↑↓ 移动   Space 勾选   Enter 保存   Esc 返回",
                "  ↑↓ Move   Space Toggle   Enter Save   Esc Back"
            )
        )
    );
    let chosen = MultiSelect::with_theme(&theme)
        .with_prompt(l.t("允许自动接收的来源设备", "Allow automatic receipt from"))
        .items(&labels)
        .defaults(&defaults)
        .max_length(t.height.saturating_sub(6).max(1))
        .report(false)
        .interact_opt()?;
    Ok(chosen.map(|ids| ids.iter().map(|&i| text(&peers[i]["id"]).into()).collect()))
}

async fn senders(client: &Client, l: Language, v: &Value) -> Result<bool> {
    let Some(ids) = choose_senders(l, v)? else {
        return Ok(false);
    };
    let count = ids.len();
    client.call(Call::Senders(ids)).await?;
    if count == 0 {
        feedback(
            Warning,
            l.t(
                "名单为空，后台将拒收所有文件",
                "Empty list. Background transfers will be declined.",
            ),
        );
    } else {
        feedback(
            Good,
            &format!(
                "{count} {}",
                l.t("台设备已获自动接收授权", "senders allowed")
            ),
        );
    }
    Ok(true)
}

async fn policy(client: &Client, l: Language, v: &Value) -> Result<bool> {
    let keys = ["selected", "all", "manual", "off"];
    let options = [
        l.t(
            "仅指定设备自动接收  ·  推荐",
            "Selected devices  ·  Recommended",
        ),
        l.t("所有可信设备自动接收", "All trusted devices"),
        l.t(
            "每次手动确认  ·  仅前台",
            "Confirm each time  ·  Foreground only",
        ),
        l.t("禁止接收文件", "Disable receipt"),
    ]
    .map(String::from);
    let current = keys
        .iter()
        .position(|k| v["config"]["auto-receive"] == *k)
        .unwrap_or(0);
    let Some(i) = ui::choose(l.t("接收策略", "Receipt policy"), &options, current)? else {
        return Ok(false);
    };
    if i == 0 {
        return senders(client, l, v).await;
    }
    if i == 1
        && current != i
        && !ui::confirm(l.t(
            "允许全部可信设备自动发送文件？",
            "Allow all trusted devices?",
        ))?
    {
        return Ok(false);
    }
    if current != i {
        client
            .call(Call::Set("auto-receive".into(), keys[i].into()))
            .await?;
    }
    let note = if i == 2 {
        l.t(
            "手动确认请运行 ruxhop receive，后台不能确认",
            "Use ruxhop receive to confirm in the foreground",
        )
    } else {
        ui::mode(l, &json!(keys[i]))
    };
    feedback(Good, note);
    Ok(true)
}

pub async fn first_login(client: &Client, l: Language) -> Result<bool> {
    let v = client.call(Call::View).await?;
    let n = commands::devices(&v)?.len();
    feedback(
        Good,
        &format!(
            "{}  {}  ·  {} {}",
            l.t("登录成功", "Signed in"),
            safe(text(&v["me"])),
            n,
            l.t("台设备", "devices")
        ),
    );
    if !policy(client, l, &v).await? {
        feedback(
            Warning,
            l.t(
                "保留当前策略，稍后可用 ruxhop config 修改",
                "Policy unchanged. Use ruxhop config to edit.",
            ),
        );
        return Ok(false);
    }
    Ok(true)
}

// Called only after the one-shot client has dropped its identity lock.
pub async fn offer_service(paths: &Paths, l: Language) -> Result<()> {
    if matches!(paths.read()?.auto_receive, Mode::Manual | Mode::Off) {
        return Ok(());
    }
    if crate::host::connect(&paths.socket).await?.is_none() {
        if !ui::confirm(l.t("立即启动后台接收服务？", "Start background reception now?"))?
        {
            feedback(Id, "ruxhop start");
            return Ok(());
        }
        service::manage(paths, "start").await?;
        feedback(Good, l.t("后台接收已启动", "Receiver started"));
    }
    if service::managed(paths)
        && !service::enabled(paths)
        && ui::confirm(l.t("开启登录自启动？", "Start at user login?"))?
    {
        service::autostart(paths, true)?;
        feedback(Good, l.t("已开启登录自启动", "Autostart enabled"));
    }
    Ok(())
}

fn fields(t: Screen, l: Language, cfg: &Value) -> Vec<(&'static str, &'static str, String)> {
    let toggle = |key: &str| {
        if cfg[key] == true {
            t.paint(Good, l.t("● 已开启", "● On"))
        } else {
            t.paint(Quiet, l.t("○ 已关闭", "○ Off"))
        }
    };
    let size = |key: &str| ui::size(cfg[key].as_u64().unwrap_or_default());
    let mut fields = vec![
        (
            "name",
            l.t("设备名称", "Device"),
            t.paint(Host, safe(text(&cfg["name"]))),
        ),
        (
            "receive-dir",
            l.t("接收目录", "Inbox"),
            safe(text(&cfg["receive-dir"])),
        ),
        (
            "language",
            l.t("显示语言", "Language"),
            text(&cfg["language"]).into(),
        ),
        (
            "internet",
            l.t("互联网互传", "Internet"),
            toggle("internet"),
        ),
        (
            "autostart",
            l.t("登录自启动", "Autostart"),
            toggle("autostart"),
        ),
        (
            "auto-receive",
            l.t("接收策略", "Receipt policy"),
            t.paint(Title, ui::mode(l, &cfg["auto-receive"])),
        ),
    ];
    if cfg["auto-receive"] == "selected" {
        let count = cfg["allow"].as_array().map_or(0, Vec::len);
        let detail = format!("{count} {}", l.t("台设备", "devices"));
        fields.push((
            "allow",
            l.t("授权设备", "Senders"),
            t.paint(if count > 0 { Good } else { Warning }, detail),
        ));
    }
    fields.extend([
        ("max-size", l.t("单文件上限", "Max file"), size("max-size")),
        (
            "min-free",
            l.t("保留空间", "Disk reserve"),
            size("min-free"),
        ),
    ]);
    fields
}

pub fn list(l: Language, cfg: &Value) {
    let t = Screen::out();
    println!("{}", t.section(l.t("RuxHop 设置", "RuxHop settings"), ""));
    for (key, title, detail) in fields(t, l, cfg) {
        let label = if t.width >= 62 {
            format!("{}  {}", cell(title, 15), t.paint(Quiet, cell(key, 13)))
        } else {
            cell(key, 13)
        };
        println!("{}", t.line(format!("  {label}  {detail}")));
        if key == "allow"
            && let Some(devices) = cfg["allow"].as_array()
        {
            for d in devices {
                println!(
                    "{}",
                    t.line(format!(
                        "    {}  {}",
                        t.paint(Id, short(text(&d["id"]))),
                        safe(text(&d["name"]))
                    ))
                );
            }
        }
    }
}

async fn edit(
    paths: &Paths,
    client: &Client,
    l: Language,
    v: &Value,
    cfg: &Value,
    key: &str,
    title: &str,
) -> Result<()> {
    let value = match key {
        "auto-receive" => {
            policy(client, l, v).await?;
            return Ok(());
        }
        "allow" => {
            senders(client, l, v).await?;
            return Ok(());
        }
        "autostart" | "internet" => (!cfg[key].as_bool().unwrap_or(false)).to_string(),
        "language" => {
            let Some(n) = ui::choose(
                title,
                &["简体中文".into(), "English".into()],
                usize::from(l == Language::En),
            )?
            else {
                return Ok(());
            };
            ["zh-CN", "en-US"][n].into()
        }
        "max-size" | "min-free" => ui::input(
            &format!("{title} (B/KiB/MiB/GiB)"),
            Some(&cfg[key].to_string()),
        )?,
        _ => ui::input(title, cfg[key].as_str())?,
    };
    commands::config(
        paths,
        client,
        ConfigAction::Set {
            key: key.into(),
            value,
        },
        v,
    )
    .await?;
    Ok(())
}

pub async fn menu(paths: &Paths, client: &Client) -> Result<()> {
    ensure!(ui::interactive(), "terminal");
    let mut cursor = 0;
    loop {
        let l = paths.read()?.language;
        let v = client.call(Call::View).await?;
        let cfg = commands::config(paths, client, ConfigAction::List, &v).await?;
        let t = Screen::err();
        let fields = fields(t, l, &cfg);
        let labels: Vec<_> = fields
            .iter()
            .map(|(key, title, value)| {
                let category = match *key {
                    "name" => l.t("基础", "General"),
                    "internet" => l.t("网络", "Network"),
                    "auto-receive" => l.t("接收", "Receipt"),
                    _ => "",
                };
                let prefix = if t.width >= 56 {
                    format!("{}  ", t.paint(Brand, cell(category, 8)))
                } else {
                    String::new()
                };
                format!("{prefix}{}  {value}", cell(title, 15))
            })
            .collect();
        let Some(i) = ui::choose(
            l.t(
                "RuxHop 设置  ·  Enter 修改  Esc 返回",
                "RuxHop settings  ·  Enter edit  Esc back",
            ),
            &labels,
            cursor.min(labels.len() - 1),
        )?
        else {
            return Ok(());
        };
        cursor = i;
        let (key, title, _) = &fields[i];
        if let Err(err) = edit(paths, client, l, &v, &cfg, key, title).await {
            ui::failure(l, false, &err);
        }
    }
}
