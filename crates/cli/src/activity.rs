//! Group by actual send, never just by device, time or file name.
use crate::{
    host::{Call, Client},
    progress,
    settings::Language,
    status,
    terminal::{Screen, Tone::*, cell},
    ui::{self, safe, short, size, text},
};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::collections::BTreeMap;

pub struct Group<'a> {
    pub key: String,
    pub head: &'a Value,
    pub live: bool,
    pub count: usize,
    pub index: usize,
    pub items: BTreeMap<usize, &'a Value>,
    pub listing: &'a Value,
    pub rate: Option<u64>,
}

fn key(job: &Value) -> String {
    if let Some(batch) = job["batch"]["id"].as_str() {
        format!(
            "b/{}/{}/{}",
            text(&job["peer"]),
            job["incoming"] == true,
            batch
        )
    } else {
        format!("j/{}", text(&job["id"]))
    }
}

pub fn groups(view: &Value) -> Vec<Group<'_>> {
    let mut rows: Vec<Group> = Vec::new();
    // Live first, then newest first. A retry supersedes the older attempt at that index.
    for (source, live) in [("jobs", true), ("recent", false)] {
        for j in view[source].as_array().into_iter().flatten() {
            let key = key(j);
            let count = j["batch"]["count"].as_u64().unwrap_or(1).clamp(1, 500) as usize;
            let index = (j["batch"]["index"].as_u64().unwrap_or(1) as usize).clamp(1, count);
            if let Some(row) = rows.iter_mut().find(|r| r.key == key) {
                if count == row.count {
                    row.items.entry(index).or_insert(j);
                }
                continue;
            }
            rows.push(Group {
                key,
                head: j,
                live,
                count,
                index,
                items: BTreeMap::from([(index, j)]),
                listing: &view["lists"][text(&j["id"])],
                rate: j["bytesPerSecond"].as_u64(),
            });
        }
    }
    rows
}

pub fn speed(rate: Option<u64>) -> String {
    rate.map_or_else(|| "—".into(), |n| format!("{}/s", size(n)))
}

impl Group<'_> {
    pub fn id(&self) -> &str {
        text(&self.head["id"])
    }
    pub fn incoming(&self) -> bool {
        self.head["incoming"] == true
    }
    pub fn device(&self, v: &Value) -> String {
        status::peer_name(v, text(&self.head["peer"]))
    }
    pub fn file(&self, i: usize) -> &Value {
        self.items
            .get(&i)
            .copied()
            .unwrap_or_else(|| &self.listing["files"][i - 1])
    }
    pub fn phase(&self, i: usize) -> &str {
        if let Some(job) = self.items.get(&i) {
            return text(&job["status"]);
        }
        if let Some(s) = self.listing["results"][i - 1]
            .as_str()
            .filter(|s| !s.is_empty())
        {
            return s;
        }
        if self.live && i > self.index {
            "queued"
        } else {
            "unknown"
        }
    }
    pub fn bytes(&self) -> (u64, u64) {
        let batch = &self.head["batch"];
        let n = self.head["done"].as_u64().unwrap_or(0);
        let total = batch["totalBytes"]
            .as_u64()
            .or_else(|| self.head["size"].as_u64())
            .unwrap_or(0);
        (
            batch["offsetBytes"]
                .as_u64()
                .unwrap_or(0)
                .saturating_add(n)
                .min(total),
            total,
        )
    }
    pub fn arrow(&self, t: Screen) -> String {
        if self.incoming() {
            t.paint(Good, "↓")
        } else {
            t.paint(Id, "↑")
        }
    }
    pub fn title(&self, l: Language) -> String {
        if self.count == 1 {
            safe(text(&self.head["name"]))
        } else {
            format!("{} {}", self.count, l.t("个文件", "files"))
        }
    }
    pub fn row(&self, t: Screen, l: Language, v: &Value, selected: bool) -> String {
        let (n, total) = self.bytes();
        let wide = t.width >= 75;
        let medium = t.width >= 51;
        let names = if wide {
            (t.width - 59).clamp(12, 22)
        } else if medium {
            12
        } else {
            t.width.saturating_sub(23).min(14)
        };
        let mut line = format!(
            "{}{} {} {} ",
            if selected {
                t.paint(Brand, "› ")
            } else {
                "  ".into()
            },
            self.arrow(t),
            t.paint(
                if selected { Title } else { Id },
                cell(&self.device(v), names)
            ),
            cell(&format!("{}/{}", self.index, self.count), 7)
        );
        if total == 0 || !matches!(text(&self.head["status"]), "sending" | "receiving") {
            line += &t.paint(Warning, ui::phase(l, self.head));
        } else {
            let len = if wide {
                (t.width - names - 47).clamp(8, 24)
            } else if medium {
                t.width.saturating_sub(48).min(12)
            } else {
                0
            };
            line += &progress::bar(t, n, total, len);
            if medium {
                line += &format!("  {}", t.paint(Good, cell(&speed(self.rate), 12)));
            }
            if wide && let Some(rate) = self.rate.filter(|&r| r > 0) {
                line += &t.paint(
                    Quiet,
                    format!("  {}", progress::clock((total - n).div_ceil(rate))),
                );
            }
        }
        t.line(line)
    }
    pub fn ask(&self, l: Language, v: &Value, whole: bool) -> String {
        let label = if whole && self.count > 1 {
            format!("{} {}", l.t("取消整批", "Cancel batch"), self.title(l))
        } else {
            format!(
                "{} {}",
                l.t("取消文件", "Cancel file"),
                safe(text(&self.head["name"]))
            )
        };
        format!("{label}?  {} · {}", self.device(v), short(self.id()))
    }
}

pub fn snapshot(t: Screen, l: Language, v: &Value) -> String {
    let rows = groups(v);
    let active = rows.iter().take_while(|r| r.live);
    let n = active.clone().count();
    let mut lines = vec![t.section(l.t("正在传输", "Transfers"), &n.to_string())];
    for row in active {
        lines.push(row.row(t, l, v, false));
    }
    if n == 0 {
        lines.push(t.paint(Quiet, l.t("  等待传输", "  Waiting for transfers")));
    }
    lines.join("\n")
}

pub fn task(l: Language, v: &Value) {
    let t = Screen::out();
    let title = match text(&v["status"]) {
        "completed" => l.t("已完成", "Completed"),
        "partial" => l.t("部分完成", "Partially completed"),
        "failed" => l.t("失败", "Failed"),
        "cancelled" => l.t("已取消", "Cancelled"),
        "queued" => l.t("已排队", "Queued"),
        _ => l.t("发送中", "Sending"),
    };
    let items = v["items"].as_array().map(Vec::as_slice).unwrap_or_default();
    println!("{}", t.section(title, text(&v["taskId"])));
    println!(
        "  {} / {}  ·  {}",
        v["completedFiles"],
        items.len(),
        ui::size(v["sentBytes"].as_u64().unwrap_or(0))
    );
    for item in items {
        println!(
            "{}",
            t.field(text(&item["status"]), ui::safe(text(&item["name"])))
        );
    }
}

pub async fn cancel(
    client: &Client,
    v: &Value,
    l: Language,
    id: Option<&str>,
    file: bool,
    yes: bool,
    machine: bool,
) -> Result<Value> {
    let rows = groups(v);
    let mut active: Vec<_> = rows.iter().filter(|r| r.live).collect();
    ensure!(!active.is_empty(), "noTransfers");
    ensure!(v["monitor"] == true, "oldService");
    if let Some(prefix) = id {
        ensure!(!prefix.is_empty(), "invalid");
        active.retain(|r| r.id().starts_with(prefix));
        ensure!(active.len() <= 1, "ambiguous");
    }
    ensure!(!yes || id.is_some(), "invalid");
    ensure!(!machine || yes, "terminal");
    let pos = if active.len() > 1 {
        let labels = active
            .iter()
            .map(|r| r.ask(l, v, !file))
            .collect::<Vec<_>>();
        ui::select(l.t("选择要取消的传输", "Select a transfer"), &labels)?
    } else {
        0
    };
    let group = active.get(pos).context("finished")?;
    ensure!(yes || ui::confirm(&group.ask(l, v, !file))?, "cancelled");
    client
        .call(Call::Cancel {
            id: group.id().to_owned(),
            whole: !file,
        })
        .await
}
