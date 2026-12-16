use crate::{
    commands::{devices, pick},
    host::{Call, Client},
    progress,
    settings::{Language, Paths},
    terminal::{Screen, Tone::*},
    ui::{self, safe, text},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tokio::time::sleep;

fn inputs(
    items: &mut Vec<String>,
    to: Option<String>,
    v: &Value,
    machine: bool,
    lang: Language,
) -> Result<String> {
    let list = devices(v)?;
    let recipient = if let Some(name) = to {
        ui::resolve(list, &name)?
    } else if items.len() > 1 {
        let first = &items[0];
        match (
            ui::resolve(list, first),
            Path::new(first).try_exists().context("file")?,
        ) {
            (Ok(_), true) => bail!("collision"),
            (Ok(device), false) => {
                items.remove(0);
                device
            }
            (Err(err), true) if err.to_string() == "unknown" => {
                ensure!(!machine && ui::interactive(), "noTarget");
                return pick(lang, v);
            }
            (Err(err), _) => return Err(err),
        }
    } else {
        ensure!(!machine && ui::interactive(), "noTarget");
        return pick(lang, v);
    };
    Ok(text(&recipient["id"]).into())
}

fn check_source(item: &str, state: &Path) -> Result<PathBuf> {
    let path = Path::new(item);
    let meta = fs::symlink_metadata(path).context("file")?;
    ensure!(meta.is_dir() || meta.is_file(), "protected");
    let source = path.canonicalize().context("file")?;
    ensure!(
        !source.starts_with(state) && !state.starts_with(&source),
        "protected"
    );
    ensure!(source.to_str().is_some(), "filename");
    Ok(source)
}

pub async fn send(
    client: &Client,
    paths: &Paths,
    mut items: Vec<String>,
    to: Option<String>,
    v: &Value,
    machine: bool,
    lang: Language,
) -> Result<(Value, u8)> {
    ensure!(v["me"].is_string(), "login");
    let peer = inputs(&mut items, to, v, machine, lang)?;
    ensure!(!items.is_empty() && items.len() <= 500, "limit");
    let state = paths.root.canonicalize()?;
    let sources = items
        .iter()
        .map(|s| check_source(s, &state))
        .collect::<Result<Vec<_>>>()?;
    let device = devices(v)?
        .iter()
        .find(|d| d["id"] == peer)
        .context("unknown")?;
    let label = safe(text(&device["name"]));
    let t = Screen::out();
    if !machine {
        eprintln!(
            "{}",
            Screen::err().section(lang.t("发送文件", "Send files"), &label)
        );
    }
    // A cold, LAN-only center session must hear at least one multicast beacon.
    if v["internet"] == false && !v["center"].is_null() && device["online"] != true {
        for _ in 0..17 {
            sleep(Duration::from_millis(200)).await;
            let s = client.call(Call::View).await?;
            if ui::resolve(devices(&s)?, &peer)?["online"] == true {
                break;
            }
        }
    }
    let started = Instant::now();
    let mut progress = progress::Progress::default();
    let mut route = device["link"].clone();
    let result = client
        .request(
            Call::Send {
                peer: peer.clone(),
                paths: sources,
            },
            |job, link| {
                if !machine {
                    if link["label"].is_string() {
                        route = link.clone();
                    }
                    progress.show(lang, job, &label, &route);
                }
            },
        )
        .await?;
    drop(progress);
    let elapsed = started.elapsed();
    if !machine
        && route.is_null()
        && let Ok(now) = client.call(Call::View).await
        && let Some(d) = crate::status::peer(&now, &peer)
    {
        route = d["link"].clone();
    }
    let items = result["items"].as_array().context("sendFailed")?;
    let mut exit = 0;
    let mut need_allow = false;
    let mut saved = 0u64;
    for item in items {
        let cause = item["error"]
            .as_str()
            .unwrap_or_else(|| text(&item["status"]));
        if item["status"] != "done" {
            let code = match cause {
                "offline" => 4,
                "cancelled" | "cancelledHere" => 130,
                _ => 5,
            };
            if exit == 0 {
                exit = code;
            }
        }
        if !machine {
            let name = safe(text(&item["name"]));
            let bytes = item["size"].as_u64().unwrap_or_default();
            if item["status"] == "done" {
                saved = saved.saturating_add(bytes);
                println!(
                    "{}",
                    t.line(format!(
                        "{}  {name}  →  {label}",
                        t.paint(Good, lang.t("✓ 发送完成", "✓ Sent"))
                    ))
                );
            } else {
                need_allow |= cause == "notAllowed";
                println!(
                    "{}",
                    t.line(format!(
                        "{}  {name}",
                        t.paint(
                            if item["status"] == "denied" {
                                Warning
                            } else {
                                Bad
                            },
                            format!("× {}", ui::problem(lang, cause))
                        )
                    ))
                );
            }
        }
    }
    if !machine {
        if need_allow {
            let id = text(&v["id"]);
            if id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
                println!(
                    "  {} {label} {}  {}",
                    lang.t("请在", "On"),
                    lang.t("上执行", "run"),
                    t.paint(Id, format!("ruxhop config allow {}", ui::short(id)))
                );
            }
        }
        if exit == 0 || saved > 0 {
            println!("{}", progress::summary(lang, saved, elapsed, &route));
        }
    }
    let mut receipt = json!({
        "success": exit == 0,
        "exit": exit,
        "device": device["name"],
        "id": peer,
        "size": result["totalBytes"],
        "duration": elapsed.as_secs_f64(),
        "items": items,
        "status": if exit == 0 { "completed" } else { "failed" }
    });
    if items.len() == 1 {
        receipt["file"] = items[0]["name"].clone();
    }
    Ok((receipt, exit))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_cannot_be_mistaken_for_destinations() {
        let d = tempfile::tempdir().unwrap();
        let name = d.path().to_str().unwrap().to_owned();
        let v = json!({"devices":[{"name":name,"id":"deadbeef01"}]});
        let mut items = vec![name.clone(), "file".into()];
        assert_eq!(
            inputs(&mut items, None, &v, true, Language::Zh)
                .unwrap_err()
                .to_string(),
            "collision"
        );
        assert_eq!(
            inputs(&mut items, Some(name), &v, true, Language::En).unwrap(),
            "deadbeef01"
        );
        assert_eq!(items.len(), 2);
    }
}
