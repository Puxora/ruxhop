use crate::{
    progress,
    settings::Language,
    terminal::{
        Screen,
        Tone::{self, *},
        cell,
    },
    ui::{self, mode, role, route, safe, short, size, text},
};
use chrono::{DateTime, Local};
use serde_json::Value;

pub fn peer<'a>(v: &'a Value, id: &str) -> Option<&'a Value> {
    v["devices"].as_array()?.iter().find(|d| d["id"] == id)
}
pub fn peer_name(v: &Value, id: &str) -> String {
    peer(v, id)
        .and_then(|d| d["name"].as_str())
        .map(safe)
        .unwrap_or_else(|| short(id).to_owned())
}

pub fn sorted(v: &Value) -> Vec<&Value> {
    let mut peers: Vec<_> = v["devices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["id"] != v["id"])
        .collect();
    peers.sort_by_key(|d| (d["online"] != true, text(&d["name"]).to_lowercase()));
    peers
}

pub fn eligible(device: &Value) -> bool {
    device["guest"] != true && device["kind"] != "web"
}

fn route_tone(link: &Value) -> Tone {
    match text(&link["label"]) {
        "lan" | "direct" => Good,
        "virtualDirect" => Direct,
        "privateRelay" | "publicRelay" | "relay" => Warning,
        _ => Quiet,
    }
}

pub fn link(t: Screen, l: Language, data: &Value, fixed: bool) -> String {
    let name = route(l, data);
    let route = t.paint(
        route_tone(data),
        if fixed { cell(name, 16) } else { name.into() },
    );
    let rtt = match data["rttMs"].as_u64() {
        Some(ms) => t.paint(
            match ms {
                0..=35 => Good,
                36..=120 => Warning,
                _ => Bad,
            },
            format!("{ms} ms"),
        ),
        None => t.paint(Quiet, "—"),
    };
    format!("{route}  {rtt}")
}

fn directory(t: Screen, l: Language, v: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let center = &v["center"];
    if let Some(url) = center["url"].as_str() {
        let (tone, label) = if center["blocked"] == true {
            (Bad, l.t("已撤销", "Revoked"))
        } else if center["expires"].as_u64().unwrap_or_default()
            <= chrono::Utc::now().timestamp() as u64
        {
            (Bad, l.t("授权已过期", "Expired"))
        } else if center["disconnected"] == true {
            (Warning, l.t("离线 · 使用缓存", "Offline · cached"))
        } else {
            (Good, l.t("已连接", "Connected"))
        };
        let state = t.paint(tone, format!("● {label}"));
        let user = t.paint(Title, safe(text(&center["account"])));
        let addr = t.paint(Quiet, safe(url));
        let label = l.t("设备中心", "Center");
        let detail = format!("{state}  {user}  {addr}");
        if console::measure_text_width(&detail) + 14 <= t.width {
            out.push(t.field(label, detail));
        } else {
            out.push(t.field(label, format!("{state}  {user}")));
            out.push(t.field("", addr));
        }
        let pool = &center["pool"];
        if let Some(rate) = pool["account_mbps"].as_u64() {
            let source = if pool["source"] == "community" {
                l.t("社区", "Community")
            } else if pool["community"] == true {
                l.t("官方回退", "Official fallback")
            } else {
                l.t("官方", "Official")
            };
            out.push(t.field(l.t("中继", "Relay"), format!("{source}  ·  {rate} Mbps")));
        }
    } else if v["revoked"] == true {
        out.push(t.paint(Bad, l.t("  ! 已移出设备组", "  ! Removed from group")));
    } else if v["owner"].is_null() && v["role"] == "desktop" {
        out.push(t.paint(
            Warning,
            l.t(
                "  请在桌面端登录或加入设备组",
                "  Sign in or join a group in the desktop app",
            ),
        ));
    } else if v["owner"].is_null() {
        out.push(t.paint(
            Warning,
            l.t(
                "  登录  ruxhop login  ·  加入  ruxhop group join",
                "  Sign in  ruxhop login  ·  Join  ruxhop group join",
            ),
        ));
    } else {
        out.push(t.field(
            l.t("设备组", "Group"),
            t.paint(Host, l.t("本地设备组", "Local group")),
        ));
    }
    out
}

fn policy(t: Screen, l: Language, v: &Value, allowed: usize, out: &mut Vec<String>) {
    let policy = &v["config"]["auto-receive"];
    let fg = v["role"] == "foreground";
    let label = mode(l, policy);
    let selected = policy == "selected";
    let detail = if selected {
        format!(
            "{}  {}",
            label,
            t.paint(
                if allowed == 0 { Warning } else { Good },
                format!("{allowed} {}", l.t("台已授权", "allowed"))
            )
        )
    } else {
        label.to_owned()
    };
    out.push(t.field(l.t("接收策略", "Receipt"), detail));
    let warning = if v["inboxAvailable"] == false {
        Some(l.t(
            "接收目录不可写，请用 ruxhop config 检查目录和权限",
            "Inbox not writable. Check the directory and permissions with ruxhop config",
        ))
    } else if v["role"] == "once" && v["me"].is_string() && policy != "off" {
        Some(if policy == "manual" {
            l.t(
                "手动接收请运行 ruxhop receive",
                "Use ruxhop receive for manual confirmation",
            )
        } else {
            l.t(
                "后台未启动 · ruxhop start",
                "Receiver stopped · ruxhop start",
            )
        })
    } else if policy == "manual" && !fg {
        Some(l.t(
            "手动确认需要前台接收，后台会拒收",
            "Manual approval requires a foreground receiver",
        ))
    } else {
        None
    };
    if let Some(w) = warning {
        out.push(t.paint(Warning, format!("  ! {w}")));
    }
    if selected && allowed == 0 && v["me"].is_string() && v["role"] == "desktop" {
        out.push(t.paint(
            Quiet,
            l.t(
                "  收件需在桌面端逐次确认",
                "  Confirm each incoming transfer in the desktop app",
            ),
        ));
    } else if selected && allowed == 0 && v["me"].is_string() {
        out.push(t.paint(
            Warning,
            l.t(
                "  ! 未授权任何设备，后台将拒收所有文件",
                "  ! No allowed senders. Background reception will reject all files.",
            ),
        ));
        out.push(t.paint(Id, "    ruxhop config  ·  ruxhop config allow <ID>"));
    }
}

fn devices(t: Screen, l: Language, v: &Value, ds: &[&Value], out: &mut Vec<String>, all: bool) {
    let n = ds.iter().filter(|d| d["online"] == true).count();
    let count = format!(
        "{}  ·  {}",
        t.paint(Good, format!("{n} {}", l.t("在线", "online"))),
        t.paint(
            Quiet,
            format!("{} {}", ds.len() - n, l.t("离线", "offline"))
        )
    );
    out.push(String::new());
    out.push(t.section(l.t("设备列表", "Devices"), &count));
    let full = t.width >= 64;
    let compact = t.width < 36;
    let show_allow = t.width >= 77 && v["config"]["auto-receive"] == "selected";
    let cols = t.width.saturating_sub(if full && show_allow {
        59
    } else if full {
        49
    } else if compact {
        13
    } else {
        23
    });
    if !compact {
        let mut header = format!(
            "  {}  {}  {}",
            cell("ID", 8),
            cell(l.t("设备", "Device"), cols),
            cell(l.t("状态", "Status"), 9)
        );
        if show_allow {
            header += &format!("  {}", cell(l.t("自动收件", "Allowed"), 8));
        }
        if full {
            header += &format!(
                "  {}  {}",
                cell(l.t("连接方式", "Connection"), 16),
                l.t("延迟", "RTT")
            );
        }
        out.push(t.paint(Quiet, header.trim_end()));
    }
    let me = safe(
        v["me"]
            .as_str()
            .unwrap_or_else(|| text(&v["config"]["name"])),
    );
    let tag = l.t("[本机]", "[this]");
    let id = short(text(&v["id"]));
    let fields = |id: &str, name: &str, status: &str, color: Tone, path: String, auto: bool| {
        let mut row = format!(
            "  {}  {}",
            t.paint(if matches!(color, Host) { Host } else { Id }, cell(id, 8)),
            t.paint(
                match color {
                    Host => Host,
                    Quiet => Quiet,
                    _ => Title,
                },
                cell(name, cols)
            )
        );
        if !compact {
            row += &format!("  {}", t.paint(color, cell(status, 9)));
        }
        if show_allow {
            let allowed = if auto {
                t.paint(Good, cell(l.t("✓ 允许", "✓ Yes"), 8))
            } else {
                t.paint(Quiet, cell("—", 8))
            };
            row += &format!("  {allowed}");
        }
        if full {
            row += &format!("  {path}");
        }
        t.line(row)
    };
    let self_label = if compact { format!("{tag} {me}") } else { me };
    out.push(fields(
        id,
        &self_label,
        tag,
        Host,
        link(t, l, &Value::Null, true),
        false,
    ));
    for d in ds.iter().take(if all { ds.len() } else { n }) {
        let online = d["online"] == true;
        let name = safe(text(&d["name"]));
        let (mark, status, color) = if online {
            ("●", l.t("在线", "Online"), Good)
        } else {
            ("○", l.t("离线", "Offline"), Quiet)
        };
        let label = if compact {
            format!("{mark} {name}")
        } else {
            name
        };
        let none = Value::Null;
        let data = if online { &d["link"] } else { &none };
        out.push(fields(
            short(text(&d["id"])),
            &label,
            &format!("{mark} {status}"),
            color,
            link(t, l, data, true),
            d["auto"] == true && eligible(d),
        ));
    }
}

pub fn render(t: Screen, l: Language, v: &Value, all: bool) -> String {
    let ds = sorted(v);
    let state = t.paint(
        if v["role"] == "once" { Warning } else { Good },
        format!("● {}", role(l, v)),
    );
    let mut lines = vec![t.section(&format!("RuxHop  v{}", env!("CARGO_PKG_VERSION")), &state)];
    if all
        || v["center"]["disconnected"] == true
        || v["center"]["blocked"] == true
        || v["me"].is_null()
    {
        lines.extend(directory(t, l, v));
        lines.push(t.field(
            l.t("网络模式", "Network"),
            t.paint(
                Direct,
                if v["internet"] == true {
                    l.t("允许跨网", "Internet enabled")
                } else {
                    l.t("仅局域网", "LAN only")
                },
            ),
        ));
    }
    if all {
        lines.push(t.field(l.t("接收目录", "Inbox"), safe(text(&v["inbox"]))));
    }
    let mut details = Vec::new();
    policy(
        t,
        l,
        v,
        ds.iter()
            .filter(|d| d["auto"] == true && eligible(d))
            .count(),
        &mut details,
    );
    lines.extend(details.into_iter().skip(usize::from(!all)));
    if let Some(jobs) = v["jobs"].as_array().filter(|js| !js.is_empty()) {
        lines.push(String::new());
        if all {
            lines.push(t.section(l.t("正在传输", "Transfers"), &jobs.len().to_string()));
            for job in jobs {
                lines.extend(progress::snapshot(
                    t,
                    l,
                    v,
                    job,
                    job["bytesPerSecond"].as_u64(),
                ));
            }
        } else {
            lines.push(crate::activity::snapshot(t, l, v));
        }
    }
    devices(t, l, v, &ds, &mut lines, all);
    if !all {
        lines.push(String::new());
        lines.push(t.paint(
            Id,
            l.t(
                "  ruxhop h  传输记录     ruxhop status -a  全部设备",
                "  ruxhop h  Transfers     ruxhop status -a  All devices",
            ),
        ));
    }
    lines
        .into_iter()
        .map(|line| t.line(line.trim_end()))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn history_reason<'a>(l: Language, j: &Value, reason: &'a str) -> &'a str {
    if j["incoming"] == true && j["status"] == "denied" {
        match reason {
            "notAllowed" => l.t("来源设备未获自动接收授权", "Sender not on allow list"),
            "manualOnly" => l.t("需要在前台确认", "Foreground approval required"),
            "receiveOff" => l.t("已关闭文件接收", "Reception disabled"),
            "tooLarge" => l.t("超过单文件上限", "File size limit exceeded"),
            "noSpace" => l.t("可用空间不足", "Not enough disk space"),
            "declined" => l.t("本机拒绝接收", "Declined locally"),
            _ => l.t("未确认接收", "Not confirmed"),
        }
    } else {
        ui::problem(l, reason)
    }
}

pub fn history(t: Screen, l: Language, v: &Value) -> String {
    let jobs = v["recent"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut lines = vec![t.section(l.t("传输历史", "History"), &jobs.len().to_string())];
    if jobs.is_empty() {
        lines.push(t.paint(Quiet, l.t("  暂无传输记录", "  No transfers yet")));
    }
    let today = Local::now().date_naive();
    let mut last = None;
    for j in jobs {
        let date = DateTime::from_timestamp(j["time"].as_i64().unwrap_or_default(), 0)
            .unwrap_or_default()
            .with_timezone(&Local);
        let day = date.date_naive();
        if last != Some(day) {
            last = Some(day);
            let title = match today.signed_duration_since(day).num_days() {
                0 => l.t("今天", "Today").into(),
                1 => l.t("昨天", "Yesterday").into(),
                _ => day.to_string(),
            };
            lines.push(t.paint(Title, format!("\n  {title}")));
        }
        let (color, symbol) = match text(&j["status"]) {
            "done" => (Good, "✓"),
            "denied" => (Warning, "×"),
            "cancelled" => (Quiet, "–"),
            _ => (Bad, "×"),
        };
        let arrow = if j["incoming"] == true {
            t.paint(Good, "↓")
        } else {
            t.paint(Id, "↑")
        };
        let clock = t.paint(Quiet, date.format("%H:%M:%S").to_string());
        let state = t.paint(color, format!("{symbol} {}", ui::phase(l, j)));
        let device = peer_name(v, text(&j["peer"]));
        let file = text(&j["name"]);
        let bytes = size(j["size"].as_u64().unwrap_or_default());
        if t.width >= 68 {
            lines.push(t.line(format!(
                "  {clock}  {arrow}  {}  {}  {}  {state}",
                cell(file, t.width - 58),
                cell(&bytes, 10),
                t.paint(Id, cell(&device, 16))
            )));
        } else {
            lines.push(t.line(format!("  {clock}  {arrow}  {state}  {bytes}")));
            lines.push(t.line(format!(
                "  {}  {}",
                t.paint(Id, cell(&device, 12)),
                safe(file)
            )));
        }
        if j["status"] == "denied"
            && let Some(reason) = j["error"].as_str()
        {
            lines.push(t.line(format!(
                "    {}",
                t.paint(Warning, history_reason(l, j, reason))
            )));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn screen(width: usize, color: bool) -> Screen {
        Screen {
            width,
            height: 24,
            live: true,
            rich: true,
            color,
        }
    }
    fn sample() -> Value {
        json!({
            "id":"74014515aaaaaaaa","me":"pulab","role":"background","internet":true,
            "center":{"account":"user","url":"https://relay.example.test","expires":4102444800u64},
            "inbox":"/home/claw/RuxHop","config":{"auto-receive":"selected"},
            "devices":[
                {"id":"00000000","name":"旧设备","online":false},
                {"id":"59a348ea","name":"台式机\u{1b}[0m\n长设备名称超长abcdef","online":true,
                 "link":{"rttMs":11,"label":"virtualDirect"}},
                {"id":"74014515aaaaaaaa","name":"pulab","online":true}
            ],
            "jobs":[{"id":"test","name":"report.pdf","incoming":true,"peer":"59a348ea","done":50,"size":100,
                "status":"receiving","batch":{"index":2,"count":3,"offsetBytes":100,"totalBytes":300}}]
        })
    }
    #[test]
    fn desktop_prompts_do_not_offer_linux_service_commands() {
        let mut v = sample();
        v["role"] = json!("desktop");
        let s = render(screen(92, false), Language::Zh, &v, true);
        assert!(s.contains("逐次确认") && !s.contains("后台将拒收"));
        v["me"] = Value::Null;
        v["center"] = Value::Null;
        let s = render(screen(92, false), Language::Zh, &v, true);
        assert!(s.contains("在桌面端登录") && !s.contains("ruxhop login"));
    }
    #[test]
    fn local_row_not_in_counts_or_candidates() {
        let v = sample();
        assert_eq!(sorted(&v).len(), 2);
        let s = render(screen(92, false), Language::Zh, &v, true);
        let compact = render(screen(92, false), Language::Zh, &v, false);
        assert!(
            compact.contains("[本机]")
                && !compact.contains("旧设备")
                && compact.contains("ruxhop h")
        );
        assert!(!s.contains('\x1b'));
        assert_eq!(s.matches("pulab").count(), 1);
        assert!(s.contains("[本机]") && s.contains("1 在线") && s.contains("1 离线"));
        assert!(s.find("pulab").unwrap() < s.find("59a348ea").unwrap());
        assert!(s.find("59a348ea").unwrap() < s.find("旧设备").unwrap());
        assert!(s.contains("11 ms") && s.contains("后台将拒收所有文件"));
        assert!(s.contains("50.0%") && s.contains("文件 2/3") && s.contains("批次进度 50%"));
        assert!(s.find("report.pdf").unwrap() < s.find("设备列表").unwrap());
        assert!(!eligible(&json!({"guest":true})) && !eligible(&json!({"kind":"web"})));
    }
    #[test]
    fn ansi_and_wide_characters_fit_the_terminal() {
        let mut v = sample();
        v["devices"][1]["auto"] = json!(true);
        for width in [22, 34, 40, 58, 63, 64, 79, 100] {
            for l in [Language::Zh, Language::En] {
                let result = render(screen(width, true), l, &v, false);
                assert!(result.contains("\x1b["));
                assert!(!result.contains("后台将拒收"));
                assert!(
                    result
                        .lines()
                        .all(|line| console::measure_text_width(line) <= width),
                    "{width}: {result}"
                );
            }
        }
    }
    #[test]
    fn history_shows_peer_and_uses_id_for_old_entries() {
        let mut v = sample();
        v["recent"] = json!([
            {"peer":"59a348ea","incoming":true,"status":"done","name":"one","size":8,"time":1700000000},
            {"peer":"87654321","incoming":false,"status":"denied","name":"two","size":9,"time":1700000001}
        ]);
        let h = history(screen(88, false), Language::En, &v);
        assert!(h.contains("↓") && h.contains("台式机") && h.contains("Done"));
        assert!(h.contains("↑") && h.contains("87654321") && h.contains("Declined"));
    }
}
