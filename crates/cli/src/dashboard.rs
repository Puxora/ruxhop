//! The transfer history and the live-only shortcut share navigation, rendering
//! and stable, job-scoped cancellation.
mod keys;
mod render;
#[cfg(test)]
mod tests;
use crate::{
    activity::{self, Group},
    host::{Call, Client},
    progress::Meter,
    settings::{Language, Paths},
    terminal::Screen,
    ui::{self, text},
};
use anyhow::Result;
use keys::{Key, Session};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};
#[cfg(unix)]
use tokio::signal::unix::{SignalKind, signal};

#[derive(Default)]
struct Tracking {
    meters: HashMap<String, Meter>,
    previous: Option<HashSet<String>>,
    finished: HashMap<String, Instant>,
}

impl Tracking {
    fn update(&mut self, v: &mut Value, now: Instant) {
        let mut current = HashSet::new();
        for j in v["jobs"].as_array_mut().into_iter().flatten() {
            let id = text(&j["id"]).to_owned();
            if matches!(text(&j["status"]), "sending" | "receiving") {
                let rate = self
                    .meters
                    .entry(id.clone())
                    .or_default()
                    .sample(now, j["done"].as_u64().unwrap_or(0));
                j["bytesPerSecond"] = serde_json::json!(rate);
                current.insert(id);
            }
        }
        self.meters.retain(|k, _| current.contains(k));
        let recent: HashSet<_> = v["recent"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|j| text(&j["id"]).to_owned())
            .collect();
        if let Some(prev) = self.previous.replace(recent.clone()) {
            for id in recent.difference(&prev) {
                self.finished.insert(id.clone(), now);
            }
        }
        self.finished
            .retain(|_, time| now.duration_since(*time) < Duration::from_secs(5));
    }

    fn rows<'a>(&self, v: &'a Value, live_only: bool) -> Vec<Group<'a>> {
        let mut rows = activity::groups(v);
        if live_only {
            rows.retain(|r| r.live || self.finished.contains_key(r.id()));
        }
        rows
    }
}

struct Pending {
    id: String,
    whole: bool,
    question: String,
}

#[derive(Default)]
struct Cursor {
    key: String,
    pinned: bool,
    detail: Option<usize>,
    pending: Option<Pending>,
    note: Option<(Instant, String)>,
}

impl Cursor {
    fn notify(&mut self, message: &str) {
        self.note = Some((Instant::now(), message.to_owned()));
    }
    fn select(&mut self, rows: &[Group], l: Language) -> usize {
        if !self.pinned
            && self.pending.is_none()
            && self.detail.is_none()
            && let Some(row) = rows.first().filter(|r| r.live)
        {
            self.key.clone_from(&row.key);
        }
        let pos = rows.iter().position(|r| r.key == self.key);
        if pos.is_none() {
            self.key = rows.first().map(|r| r.key.clone()).unwrap_or_default();
            self.pinned = false;
            self.detail = None;
        }
        let pos = pos.unwrap_or(0);
        if self
            .pending
            .as_ref()
            .is_some_and(|p| !rows.get(pos).is_some_and(|r| r.live && r.id() == p.id))
        {
            self.pending = None;
            self.notify(ui::problem(l, "finished"));
        }
        pos
    }
    fn key(
        &mut self,
        key: Key,
        rows: &[Group],
        pos: usize,
        l: Language,
        v: &Value,
    ) -> Option<Pending> {
        self.note = None;
        if self.pending.is_some() {
            return match key {
                Key::Confirm => self.pending.take(),
                Key::Back | Key::No | Key::Enter => {
                    self.pending = None;
                    None
                }
                _ => None,
            };
        }
        let row = rows.get(pos)?;
        match key {
            Key::Up | Key::Down => {
                self.pinned = true;
                let step = if key == Key::Up { -1 } else { 1 };
                if let Some(i) = self.detail {
                    self.detail = Some(i.saturating_add_signed(step).clamp(1, row.count));
                } else {
                    self.key = rows[pos.saturating_add_signed(step).min(rows.len() - 1)]
                        .key
                        .clone();
                }
            }
            Key::Enter if self.detail.is_none() => {
                self.pinned = true;
                self.detail = Some(row.index);
            }
            Key::Back => self.detail = None,
            Key::Cancel if row.live && self.detail.is_none_or(|i| i == row.index) => {
                if v["monitor"] == false {
                    self.notify(ui::problem(l, "oldService"));
                    return None;
                }
                let whole = self.detail.is_none() && row.count > 1;
                self.pending = Some(Pending {
                    id: row.id().into(),
                    whole,
                    question: row.ask(l, v, whole),
                });
            }
            _ => {}
        }
        None
    }
}

pub async fn run(paths: &Paths, l: Language, live_only: bool) -> Result<()> {
    // Release an offline reader immediately, so opening history never prevents
    // the receiver (or a one-shot sender) starting from another terminal.
    let initial = Client::open(paths).await?;
    let first = initial.call(Call::View).await;
    #[cfg(not(target_os = "linux"))]
    let mut connected = true;
    #[cfg(target_os = "linux")]
    let mut connected = matches!(initial, Client::Remote(_));
    initial.close().await;
    #[cfg(target_os = "linux")]
    drop(initial);
    let mut v = first?;
    #[cfg(not(target_os = "linux"))]
    let remote = Client;
    #[cfg(target_os = "linux")]
    let remote = Client::Remote(paths.socket.clone());
    #[cfg(unix)]
    let mut term = signal(SignalKind::terminate())?;
    #[cfg(unix)]
    let mut hangup = signal(SignalKind::hangup())?;
    let mut session = Session::start()?;
    let mut cursor = Cursor::default();
    let mut tracker = Tracking::default();
    tracker.update(&mut v, Instant::now());
    let mut refresh = Instant::now();
    let mut redraw = true;
    let mut last_size = (0, 0);
    loop {
        let now = Instant::now();
        if now >= refresh {
            let call = if v["monitor"] == true && connected {
                Call::Monitor
            } else {
                Call::View
            };
            if let Ok(Ok(next)) =
                tokio::time::timeout(Duration::from_secs(2), remote.call(call)).await
            {
                v = next;
                if v.get("monitor").is_none() {
                    v["monitor"] = serde_json::json!(false);
                }
                connected = true;
            } else {
                connected = false;
                v["jobs"] = serde_json::json!([]);
                v["lists"] = Value::Null;
            }
            tracker.update(&mut v, now);
            refresh = Instant::now() + Duration::from_millis(if connected { 400 } else { 1000 });
            redraw = true;
        }
        let t = Screen::err();
        let key = session.input()?;
        if key == Some(Key::Quit) {
            break;
        }
        if redraw || key.is_some() || last_size != (t.width, t.height) {
            let rows = tracker.rows(&v, live_only);
            let pos = cursor.select(&rows, l);
            if let Some(key) = key
                && let Some(request) = cursor.key(key, &rows, pos, l, &v)
            {
                match remote
                    .call(Call::Cancel {
                        id: request.id,
                        whole: request.whole,
                    })
                    .await
                {
                    Ok(_) => cursor.notify(l.t("已请求取消", "Cancellation requested")),
                    Err(err) => cursor.notify(ui::problem(l, &ui::code(&err))),
                }
                refresh = Instant::now();
            }
            let pos = cursor.select(&rows, l);
            let page = render::Page {
                t,
                l,
                v: &v,
                rows: &rows,
                pos,
                cursor: &cursor,
                live_only,
                connected,
            };
            session.draw(t, &page.lines())?;
            last_size = (t.width, t.height);
            redraw = false;
        }
        #[cfg(windows)]
        tokio::time::sleep(Duration::from_millis(35)).await;
        #[cfg(unix)]
        tokio::select! {
            _=term.recv()=>break,
            _=hangup.recv()=>break,
            _=tokio::time::sleep(Duration::from_millis(35))=>{}
        }
    }
    Ok(())
}
