use crate::{
    settings::Language,
    status,
    terminal::{Screen, Tone::*, cell},
    ui::{self, short, text},
};
use anyhow::{Context, Result};
use serde_json::Value;
pub fn devices(v: &Value) -> Result<&[Value]> {
    Ok(v["devices"].as_array().context("unknown")?)
}

pub fn id(v: &Value, target: &str) -> Result<String> {
    Ok(text(&ui::resolve(devices(v)?, target)?["id"]).into())
}

pub fn pick(lang: Language, v: &Value) -> Result<String> {
    let list = status::sorted(v);
    let labels = labels(lang, &list);
    let index = ui::select(lang.t("选择设备", "Select device"), &labels)?;
    Ok(text(&list[index]["id"]).into())
}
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
