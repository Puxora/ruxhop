use super::{Cursor, Group};
use crate::{
    activity::speed,
    settings::Language,
    status,
    terminal::{
        Screen,
        Tone::{self, *},
        cell,
    },
    ui::{self, safe, short, size, text},
};
use chrono::{DateTime, Local};
use serde_json::Value;

pub(super) struct Page<'a> {
    pub t: Screen,
    pub l: Language,
    pub v: &'a Value,
    pub rows: &'a [Group<'a>],
    pub pos: usize,
    pub cursor: &'a Cursor,
    pub live_only: bool,
    pub connected: bool,
}

fn window(n: usize, selected: usize, slots: usize) -> std::ops::Range<usize> {
    let start = selected
        .saturating_sub(slots / 2)
        .min(n.saturating_sub(slots));
    start..(start + slots).min(n)
}

fn label(l: Language, phase: &str) -> (Tone, &str) {
    match phase {
        "done" => (Good, l.t("完成", "Done")),
        "failed" => (Bad, l.t("失败", "Failed")),
        "denied" => (Warning, l.t("拒收", "Declined")),
        "cancelled" => (Quiet, l.t("已取消", "Cancelled")),
        "queued" => (Quiet, l.t("等待中", "Queued")),
        "partial" => (Warning, l.t("部分完成", "Partial")),
        _ => (Quiet, l.t("记录不全", "Incomplete")),
    }
}

impl Page<'_> {
    fn heading(&self) -> String {
        let Self { t, l, .. } = *self;
        let mut up = None;
        let mut down = None;
        for row in self.rows.iter().filter(|r| r.live) {
            let total = if row.incoming() { &mut down } else { &mut up };
            if let Some(rate) = row.rate {
                *total = Some(total.unwrap_or(0u64).saturating_add(rate));
            }
        }
        let info = if !self.connected {
            t.paint(
                Warning,
                l.t("后台未启动 · ruxhop start", "Offline · ruxhop start"),
            )
        } else if self.v["monitor"] == false {
            t.paint(Warning, l.t("旧版后台 · 只读", "Older service · Read-only"))
        } else if self.rows.iter().any(|r| r.live) {
            format!(
                "{}  {}",
                t.paint(Good, format!("↓ {}", speed(down))),
                t.paint(Id, format!("↑ {}", speed(up)))
            )
        } else {
            t.paint(Good, l.t("● 等待传输", "● Waiting"))
        };
        t.section(
            if self.live_only {
                l.t("实时传输", "Live")
            } else {
                l.t("传输记录", "Transfers")
            },
            &info,
        )
    }

    fn recent(&self, r: &Group, selected: bool) -> String {
        let Self { t, l, .. } = *self;
        let time = DateTime::from_timestamp(r.head["time"].as_i64().unwrap_or(0), 0)
            .unwrap_or_default()
            .with_timezone(&Local);
        let timestamp = if time.date_naive() == Local::now().date_naive() {
            time.format("%H:%M")
        } else {
            time.format("%m-%d")
        };
        let state = if r.count == 1 {
            text(&r.head["status"])
        } else if r.items.values().all(|j| j["status"] == "done") {
            if r.items.len() == r.count {
                "done"
            } else {
                "unknown"
            }
        } else if r.items.values().any(|j| j["status"] == "done") {
            "partial"
        } else {
            text(&r.head["status"])
        };
        let (tone, name) = label(l, state);
        let cols = if t.width >= 64 {
            16
        } else if t.width >= 42 {
            10
        } else {
            0
        };
        let peer = if cols > 0 {
            format!("{}  ", t.paint(Id, cell(&r.device(self.v), cols)))
        } else {
            String::new()
        };
        let title = cell(&r.title(l), t.width.saturating_sub(25 + cols).max(3));
        format!(
            "{}{}  {}  {peer}{}  {}",
            if selected {
                t.paint(Brand, "› ")
            } else {
                "  ".into()
            },
            t.paint(Quiet, timestamp.to_string()),
            r.arrow(t),
            if selected {
                t.paint(Title, title)
            } else {
                title
            },
            t.paint(tone, name)
        )
    }

    fn summary(&self, r: &Group) -> String {
        let Self { t, l, .. } = *self;
        let selected = self.cursor.detail.map(|i| r.file(i));
        let j = selected.unwrap_or(r.head);
        let mut fields = vec![t.paint(Quiet, short(j["id"].as_str().unwrap_or_else(|| r.id())))];
        if let Some(i) = self.cursor.detail
            && (!r.live || i != r.index)
        {
            fields.push(safe(text(&j["name"])));
            if let Some(reason) = j["error"].as_str() {
                fields.push(t.paint(Warning, status::history_reason(l, j, reason)));
            } else if let Some(path) = j["path"].as_str() {
                fields.push(safe(path));
            }
            return format!("  {}", fields.join("  ·  "));
        }
        if r.live {
            fields.push(t.paint(
                Title,
                cell(text(&j["name"]), t.width.saturating_sub(55).clamp(10, 48)).trim_end(),
            ));
            fields.push(format!(
                "{} / {}",
                size(j["done"].as_u64().unwrap_or(0)),
                size(j["size"].as_u64().unwrap_or(0))
            ));
            if let Some(peer) = status::peer(self.v, text(&j["peer"]))
                && peer["link"]["label"].is_string()
            {
                fields.push(status::link(t, l, &peer["link"], false));
            }
        } else {
            let done = r.items.values().filter(|j| j["status"] == "done").count();
            if r.count > 1 {
                fields.push(format!("{} {done}/{}", l.t("已完成", "Done"), r.count));
            }
            if done < r.count {
                let saved = r
                    .items
                    .values()
                    .filter(|j| j["status"] == "done")
                    .fold(0u64, |n, j| {
                        n.saturating_add(j["size"].as_u64().unwrap_or(0))
                    });
                fields.push(format!("{} / {}", size(saved), size(r.bytes().1)));
            } else {
                fields.push(size(r.bytes().1));
            }
            if let Some(reason) = j["error"].as_str() {
                fields.push(t.paint(Warning, status::history_reason(l, j, reason)));
            } else if let Some(path) = j["path"].as_str().filter(|_| r.count == 1) {
                fields.push(safe(path));
            }
        }
        format!("  {}", fields.join("  ·  "))
    }

    fn list(&self, out: &mut Vec<String>, slots: usize) {
        let Self { l, t, .. } = *self;
        if self.rows.is_empty() {
            out.push(t.paint(
                Quiet,
                if self.live_only {
                    l.t("  暂无进行中的任务", "  No active transfers")
                } else {
                    l.t("  暂无传输记录", "  No transfers yet")
                },
            ));
            return;
        }
        let active = self.rows.iter().take_while(|r| r.live).count();
        let cap = if self.pos < active { active + 3 } else { 10 };
        let range = window(
            self.rows.len(),
            self.pos,
            slots.saturating_sub(2).max(1).min(cap),
        );
        for i in range.clone() {
            let row = &self.rows[i];
            if i == range.start || i == active {
                let (label, n) = if row.live {
                    (l.t("进行中", "Active"), active)
                } else {
                    (l.t("最近", "Recent"), self.rows.len() - active)
                };
                out.push(t.paint(if row.live { Id } else { Quiet }, format!("  {label}  {n}")));
            }
            out.push(if row.live {
                row.row(t, l, self.v, self.pos == i)
            } else {
                self.recent(row, self.pos == i)
            });
        }
    }

    fn detail(&self, r: &Group, selected: usize, out: &mut Vec<String>, slots: usize) {
        let Self { l, t, .. } = *self;
        out.push(if r.live {
            r.row(t, l, self.v, false)
        } else {
            self.recent(r, false)
        });
        for idx in window(r.count, selected - 1, slots.saturating_sub(1).max(1)) {
            let i = idx + 1;
            let item = r.file(i);
            let (tone, phase) = if r.live && i == r.index {
                (Id, ui::phase(l, item))
            } else {
                label(l, r.phase(i))
            };
            let bytes = item["size"]
                .as_u64()
                .map(size)
                .unwrap_or_else(|| "—".to_string());
            let name = item["name"]
                .as_str()
                .map(safe)
                .unwrap_or_else(|| format!("{} {i}", l.t("文件", "File")));
            let wide = t.width >= 46;
            let name = cell(
                &name,
                t.width.saturating_sub(if wide { 33 } else { 18 }).max(3),
            );
            let marker = if selected == i {
                t.paint(Brand, "› ")
            } else {
                "  ".into()
            };
            let size = if wide {
                format!("{}  ", t.paint(Quiet, cell(&bytes, 11)))
            } else {
                String::new()
            };
            out.push(format!(
                "{marker}{i:>3}  {}  {size}{}",
                if i == selected {
                    t.paint(Title, name)
                } else {
                    name
                },
                t.paint(tone, phase)
            ));
        }
    }

    fn footer(&self, row: Option<&Group>) -> String {
        let Self { l, t, .. } = *self;
        if let Some(p) = &self.cursor.pending {
            return t.paint(Warning, format!("  [y/N]  {}", p.question));
        }
        if let Some((when, note)) = &self.cursor.note
            && when.elapsed().as_secs() < 3
        {
            return t.paint(Warning, format!("  {note}"));
        }
        let mut keys = vec![];
        let detail = self.cursor.detail;
        if let Some(r) = row {
            if r.live && self.v["monitor"] != false && detail.is_none_or(|i| i == r.index) {
                keys.push(t.paint(
                    Warning,
                    if detail.is_none() && r.count > 1 {
                        l.t("X 取消整批", "X Cancel batch")
                    } else {
                        l.t("X 取消文件", "X Cancel file")
                    },
                ));
            }
            keys.push(t.paint(
                Id,
                if detail.is_some() {
                    l.t("Esc 返回", "Esc Back")
                } else {
                    l.t("Enter 明细", "Enter Details")
                },
            ));
            if t.width >= 58 {
                keys.push(t.paint(Quiet, l.t("↑↓ 选择", "↑↓ Select")));
            }
        }
        keys.push(t.paint(Quiet, l.t("Q 退出", "Q Quit")));
        format!("  {}", keys.join("   "))
    }

    pub(super) fn lines(&self) -> Vec<String> {
        let mut out = vec![self.heading()];
        let row = self.rows.get(self.pos);
        let limit = self.t.height.saturating_sub(1).max(1);
        let summary = limit >= 6 && row.is_some();
        let slots = limit.saturating_sub(if summary { 5 } else { 2 });
        if let (Some(r), Some(i)) = (row, self.cursor.detail) {
            self.detail(r, i, &mut out, slots)
        } else {
            self.list(&mut out, slots)
        }
        if summary && let Some(r) = row {
            out.push(String::new());
            out.push(self.summary(r));
            out.push(String::new());
        }
        out.truncate(limit.saturating_sub(1));
        out.push(self.footer(row));
        out.into_iter().map(|line| self.t.line(line)).collect()
    }
}
