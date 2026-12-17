use crate::{
    args::{ConfigAction, Group, Login},
    host::{Call, Client},
    service,
    settings::{Language, Paths, boolean},
    ui::{self, safe, text},
};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Read},
    path::Path,
    time::{Duration, Instant},
};
use tokio::time::sleep;
use zeroize::Zeroizing;

fn secret(stdin: bool, prompt: &str) -> Result<Zeroizing<String>> {
    let mut value = Zeroizing::new(String::new());
    if stdin {
        io::stdin().lock().take(8193).read_line(&mut value)?;
        ensure!(value.len() <= 8192, "invalid");
        while value.ends_with(['\r', '\n']) {
            value.pop();
        }
    } else {
        ensure!(ui::interactive(), "terminal");
        *value = dialoguer::Password::with_theme(&dialoguer::theme::ColorfulTheme::default())
            .with_prompt(prompt)
            .interact()?;
    }
    ensure!(!value.is_empty(), "invalid");
    Ok(value)
}

fn grant(value: &str, server: Option<String>) -> Result<Value> {
    let (url, token) = if let Some(encoded) = value.strip_prefix("ruxhop:login:1:") {
        let raw = Zeroizing::new(STANDARD.decode(encoded).context("invite")?);
        let (url, token): (String, String) = serde_json::from_slice(&raw).context("invite")?;
        ensure!(
            server
                .as_ref()
                .is_none_or(|v| v.trim_end_matches('/') == url),
            "address"
        );
        (url, token)
    } else {
        (server.context("address")?, value.into())
    };
    ensure!(
        token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()),
        "invite"
    );
    Ok(json!({"op":"redeem","url":url,"token":token}))
}

pub async fn login(
    client: &Client,
    args: Login,
    view: &Value,
    lang: Language,
    machine: bool,
) -> Result<Value> {
    ensure!(
        view["center"].is_null() || view["center"]["blocked"] == true,
        "bound"
    );
    let prompt = ui::interactive() && !machine && !args.grant_stdin && !args.password_stdin;
    let credentials = if args.grant || args.grant_stdin {
        ensure!(!machine || args.grant_stdin, "terminal");
        if prompt
            && let Some(base) = args
                .server
                .as_deref()
                .or(option_env!("VITE_RUXHOP_PUBLIC_URL"))
        {
            println!(
                "{}  {}/?login",
                lang.t("浏览器授权", "Browser login"),
                safe(base.trim_end_matches('/'))
            );
        }
        let key = secret(args.grant_stdin, lang.t("一次性授权", "One-time grant"))?;
        let value = grant(key.trim(), args.server)?;
        if prompt
            && !ui::confirm(&format!(
                "{} {}?",
                lang.t("登录", "Sign in to"),
                safe(text(&value["url"]))
            ))?
        {
            bail!("cancelled");
        }
        value
    } else {
        let url = match args.server {
            Some(v) => v,
            None if prompt => ui::input(lang.t("设备中心地址", "Center URL"), None)?,
            _ => bail!("address"),
        };
        let user = match args.user {
            Some(v) => v,
            None if prompt => ui::input(lang.t("用户名", "Username"), None)?,
            _ => bail!("credentials"),
        };
        ensure!(prompt || args.password_stdin, "terminal");
        let password = secret(args.password_stdin, lang.t("密码", "Password"))?;
        json!({"op":"login","url":url,"username":user,"password":*password})
    };
    let name = match args.name {
        Some(v) => v,
        None if prompt => ui::input(
            lang.t("设备名称", "Device name"),
            Some(text(&view["config"]["name"])),
        )?,
        None => text(&view["config"]["name"]).into(),
    };
    let internet = match args.internet {
        Some(value) => Some(boolean(&value)?),
        None if prompt => Some(
            dialoguer::Confirm::with_theme(&dialoguer::theme::ColorfulTheme::default())
                .with_prompt(lang.t("开启互联网互传？", "Allow Internet transfers?"))
                .default(view["internet"] == true)
                .interact()?,
        ),
        _ => None,
    };
    client
        .call(Call::Login {
            name,
            credentials,
            internet,
        })
        .await?;
    let v = client.call(Call::View).await?;
    Ok(json!({"name":v["me"],"id":v["id"],"devices":v["devices"],"internet":v["internet"]}))
}

use crate::targets::{devices, id};
pub async fn config(
    paths: &Paths,
    client: &Client,
    action: ConfigAction,
    v: &Value,
) -> Result<Value> {
    match action {
        ConfigAction::Set { key, value } if key == "autostart" => {
            service::autostart(paths, boolean(&value)?)?
        }
        ConfigAction::Set { key, mut value } => {
            if key == "receive-dir" {
                ensure!(!value.trim().is_empty(), "inbox");
                value = std::path::absolute(Path::new(&value))?
                    .to_str()
                    .context("file")?
                    .to_owned();
            }
            client.call(Call::Set(key, value)).await?;
        }
        ConfigAction::Allow { device } => {
            client.call(Call::Allow(id(v, &device)?, true)).await?;
        }
        ConfigAction::Deny { device } => {
            client.call(Call::Allow(id(v, &device)?, false)).await?;
        }
        ConfigAction::List => {}
    }
    let current = client.call(Call::View).await?;
    let mut result = current["config"].clone();
    if current["me"].is_string() {
        result["name"] = current["me"].clone();
    }
    if current["center"]["pool"].is_object() {
        result["pool"] = current["center"]["pool"].clone();
    }
    result["autostart"] = json!(service::enabled(paths));
    result["allow"] = devices(&current)?
        .iter()
        .filter(|d| d["auto"] == true)
        .map(|d| json!({"id":d["id"],"name":d["name"]}))
        .collect();
    Ok(result)
}

pub async fn group(
    client: &Client,
    action: Group,
    v: &Value,
    lang: Language,
    machine: bool,
) -> Result<Value> {
    let name = || text(&v["config"]["name"]).to_string();
    match action {
        Group::Create { name: n } => client.call(Call::Create(n.unwrap_or_else(name))).await?,
        Group::Revoke { device } => {
            ensure!(v["center"].is_null(), "bound");
            client.call(Call::Revoke(id(v, &device)?)).await?
        }
        Group::Invite => {
            ensure!(ui::interactive() && !machine, "terminal");
            client.call(Call::Invite).await?;
            let result = pair(client, true, 0, lang).await;
            let _ = client.call(Call::CancelInvite).await;
            result?
        }
        Group::Join { name: n, stdin } => {
            ensure!(ui::interactive() || stdin, "terminal");
            let initial_devices = v["devices"].as_array().map_or(0, Vec::len);
            let ticket = secret(
                stdin,
                lang.t("邀请或六位码", "Invitation or six-digit code"),
            )?;
            let name = n.unwrap_or_else(name);
            let started = Instant::now();
            loop {
                match client
                    .call(Call::Join(ticket.trim().into(), name.clone()))
                    .await
                {
                    Err(e)
                        if e.to_string() == "offline"
                            && ticket.trim().len() == 6
                            && started.elapsed() < Duration::from_secs(5) =>
                    {
                        sleep(Duration::from_millis(300)).await
                    }
                    result => {
                        result?;
                        break;
                    }
                }
            }
            pair(client, false, initial_devices, lang).await?
        }
    };
    let current = client.call(Call::View).await?;
    Ok(json!({"id":current["id"],"name":current["me"],"owner":current["owner"]}))
}

async fn pair(
    client: &Client,
    owner: bool,
    initial_devices: usize,
    lang: Language,
) -> Result<Value> {
    let started = Instant::now();
    let mut displayed = false;
    let mut answered = false;
    loop {
        let v = client.call(Call::View).await?;
        if owner && !displayed && v["invite"]["ticket"].is_string() {
            eprintln!(
                "{}  {}\n{}",
                lang.t("配对码", "Pairing code"),
                text(&v["invite"]["code"]),
                text(&v["invite"]["ticket"])
            );
            displayed = true;
        }
        if !owner {
            let current_devices = v["devices"].as_array().map_or(0, Vec::len);
            if current_devices > initial_devices {
                return Ok(json!({}));
            }
            if v["joining"].is_null() {
                bail!("{}", v["error"].as_str().unwrap_or("denied"));
            }
            if let Some(code) = v["joining"].as_str().filter(|s| !s.is_empty())
                && !displayed
            {
                eprintln!(
                    "{}  {code}",
                    lang.t("请在管理设备核对数字", "Compare on the owner device")
                );
                displayed = true;
            }
        }
        let kind = if owner { "join" } else { "verify" };
        if !answered
            && let Some(p) = v["requests"]
                .as_array()
                .and_then(|ps| ps.iter().find(|p| p["type"] == kind))
        {
            let prompt = format!(
                "{}  {}  {}",
                safe(text(&p["name"])),
                text(&p["code"]),
                lang.t("两端数字一致，允许配对？", "Codes match, allow pairing?")
            );
            let yes = ui::confirm(&prompt).unwrap_or(false);
            client
                .call(Call::Answer(text(&p["id"]).into(), yes))
                .await?;
            ensure!(yes, "denied");
            answered = true;
        }
        if owner && answered && v["invite"].is_null() {
            sleep(Duration::from_millis(450)).await;
            return Ok(json!({}));
        }
        ensure!(
            started.elapsed() < Duration::from_secs(if owner { 300 } else { 120 }),
            "expired"
        );
        sleep(Duration::from_millis(150)).await;
    }
}
