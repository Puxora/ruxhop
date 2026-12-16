use crate::{
    settings::Language,
    status,
    terminal::{Frame, Screen, Tone::*},
    ui::{self, safe, size, text},
};
use serde_json::Value;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Meter {
    samples: VecDeque<(Instant, u64)>,
}
impl Meter {
    /// Use deltas from the first observation, so a resumed transfer never counts old bytes.
    pub fn sample(&mut self, now: Instant, done: u64) -> Option<u64> {
        if self.samples.back().is_some_and(|&(_, n)| done < n) {
            self.samples.clear();
        }
        self.samples.push_back((now, done));
        while self.samples.len() > 2 && now.duration_since(self.samples[1].0).as_secs() >= 3 {
            self.samples.pop_front();
        }
        let &(then, start) = self.samples.front()?;
        let span = now.duration_since(then);
        (span >= Duration::from_millis(150))
            .then(|| ((done - start) as f64 / span.as_secs_f64()) as u64)
    }
}

/// Two snapshots give a one-shot status display a rate without changing the
/// automation schema or counting a resumed prefix as newly received bytes.
pub async fn sample_active(client: &crate::host::Client, view: &mut Value) -> anyhow::Result<()> {
    let active = view["jobs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|job| matches!(text(&job["status"]), "sending" | "receiving"));
    let mut meters = std::collections::HashMap::new();
    for job in active {
        let mut meter = Meter::default();
        meter.sample(Instant::now(), job["done"].as_u64().unwrap_or_default());
        meters.insert(text(&job["id"]).to_owned(), meter);
    }
    if meters.is_empty() {
        return Ok(());
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    *view = client.call(crate::host::Call::View).await?;
    for job in view["jobs"].as_array_mut().into_iter().flatten() {
        if let Some(meter) = meters.get_mut(text(&job["id"])) {
            job["bytesPerSecond"] = serde_json::json!(
                meter.sample(Instant::now(), job["done"].as_u64().unwrap_or_default())
            );
        }
    }
    Ok(())
}

pub fn clock(seconds: u64) -> String {
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3600 {
        format!("{}m {:02}s", seconds / 60, seconds % 60)
    } else {
        format!("{}h {:02}m", seconds / 3600, seconds / 60 % 60)
    }
}

pub fn bar(t: Screen, n: u64, size: u64, len: usize) -> String {
    let blocks = n
        .min(size)
        .saturating_mul(len as u64)
        .checked_div(size)
        .unwrap_or(0) as usize;
    let pct = n
        .min(size)
        .saturating_mul(1000)
        .checked_div(size)
        .unwrap_or(0);
    let tone = if n == size && size > 0 { Good } else { Id };
    format!(
        "{}{} {}",
        t.paint(tone, "█".repeat(blocks)),
        t.paint(Quiet, "░".repeat(len - blocks)),
        t.paint(Title, format!("{:>3}.{}%", pct / 10, pct % 10))
    )
}

pub fn snapshot(t: Screen, l: Language, v: &Value, job: &Value, rate: Option<u64>) -> Vec<String> {
    let id = text(&job["peer"]);
    let peer = status::peer_name(v, id);
    let link = status::peer(v, id)
        .map(|d| &d["link"])
        .unwrap_or(&Value::Null);
    rows(t, l, job, &peer, link, rate)
}

fn rows(
    t: Screen,
    l: Language,
    job: &Value,
    name: &str,
    link: &Value,
    rate: Option<u64>,
) -> Vec<String> {
    let n = job["done"].as_u64().unwrap_or_default();
    let total = job["size"].as_u64().unwrap_or_default();
    let batch = &job["batch"];
    let incoming = job["incoming"] == true;
    let arrow = if incoming {
        t.paint(Good, "↓")
    } else {
        t.paint(Id, "↑")
    };
    let phase = t.paint(if incoming { Good } else { Id }, ui::phase(l, job));
    let mut out = vec![t.line(format!(
        "  {arrow} {phase}  {}  {}",
        t.paint(Title, name),
        safe(text(&job["name"]))
    ))];
    let bytes = format!("{} / {}", size(n), size(total));
    let wide = t.width >= 58;
    let space = if wide { 34 } else { 11 };
    let bar = bar(t, n, total, t.width.saturating_sub(space).min(38));
    if wide {
        out.push(t.line(format!("  {bar}   {bytes}")));
    } else {
        out.push(t.line(format!("  {bar}")));
        out.push(t.line(format!("  {bytes}")));
    }
    let mut detail = vec![];
    if let Some(bps) =
        rate.filter(|_| n < total && matches!(text(&job["status"]), "sending" | "receiving"))
    {
        detail.push(t.paint(Good, format!("{}/s", size(bps))));
        if bps > 0 {
            detail.push(format!(
                "{} {}",
                l.t("剩余", "ETA"),
                clock((total - n).div_ceil(bps))
            ));
        }
    }
    if link["label"].is_string() {
        detail.push(status::link(t, l, link, false));
    }
    if !detail.is_empty() {
        out.push(t.line(format!("  {}", detail.join("   "))));
    }
    if let Some(count) = batch["count"].as_u64().filter(|&n| n > 1) {
        let index = batch["index"].as_u64().unwrap_or(1);
        let total = batch["totalBytes"].as_u64().unwrap_or_default();
        let done = batch["offsetBytes"]
            .as_u64()
            .unwrap_or_default()
            .saturating_add(n);
        let percent = done
            .min(total)
            .saturating_mul(100)
            .checked_div(total)
            .unwrap_or(0);
        out.push(t.line(format!(
            "  {} {index}/{count}  ·  {} {percent}%  {} / {}",
            l.t("文件", "File"),
            l.t("批次进度", "Batch"),
            size(done),
            size(total)
        )));
    }
    out
}

#[derive(Default)]
pub struct Progress {
    id: String,
    meter: Meter,
    frame: Frame,
}
impl Progress {
    pub fn show(&mut self, lang: Language, job: &Value, name: &str, link: &Value) {
        let t = Screen::err();
        if !t.live || job.is_null() {
            return;
        }
        let id = text(&job["id"]);
        if self.id != id {
            self.id = id.to_owned();
            self.meter = Meter::default();
        }
        let speed = self
            .meter
            .sample(Instant::now(), job["done"].as_u64().unwrap_or_default());
        self.frame.draw(t, &rows(t, lang, job, name, link, speed));
    }
    #[cfg(target_os = "linux")]
    pub fn clear(&mut self) {
        self.frame.clear();
    }
}

pub fn summary(l: Language, bytes: u64, elapsed: Duration, link: &Value) -> String {
    let t = Screen::out();
    let mut pieces = vec![size(bytes), format!("{:.2} s", elapsed.as_secs_f64())];
    if bytes > 0 && elapsed >= Duration::from_millis(10) {
        let rate = (bytes as f64 / elapsed.as_secs_f64()) as u64;
        pieces.push(t.paint(Good, format!("{} {}/s", l.t("平均", "Avg"), size(rate))));
    }
    if link["label"].is_string() {
        pieces.push(status::link(t, l, link, false));
    }
    let mut lines = vec![String::from("  ")];
    for piece in pieces {
        let line = lines.last_mut().expect("initial summary line");
        if line.len() > 2
            && console::measure_text_width(line) + console::measure_text_width(&piece) + 3 > t.width
        {
            lines.push(format!("  {piece}"));
        } else {
            if line.len() > 2 {
                line.push_str("   ");
            }
            line.push_str(&piece);
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resumed_and_idle_transfers_have_real_rates() {
        let mut meter = Meter::default();
        let t = Instant::now();
        assert_eq!(meter.sample(t, 80000), None);
        assert_eq!(meter.sample(t + Duration::from_secs(1), 81000), Some(1000));
        assert_eq!(meter.sample(t + Duration::from_secs(5), 81000), Some(0));
        assert_eq!(meter.sample(t + Duration::from_secs(6), 0), None);
    }
}
