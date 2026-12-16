use super::*;
use serde_json::json;
const ZH: Language = Language::Zh;

fn sample() -> Value {
    json!({
        "devices":[{"id":"pc","name":"工作站\u{1b}[2J\n","link":{"label":"lan","rttMs":4}}],
        "jobs":[{"id":"new-1","peer":"pc","incoming":true,"name":"two.bin","status":"receiving","size":200,"done":100,
            "batch":{"id":"batch","index":2,"count":3,"totalBytes":400,"offsetBytes":100}}],
        "lists":{"new-1":{"files":[{"name":"one.bin","size":100},{"name":"two.bin","size":200},{"name":"待接收.bin","size":100}]}},
        "recent":[{"id":"old-1","peer":"pc","incoming":true,"name":"one.bin","status":"done","size":100,
            "batch":{"id":"batch","index":1,"count":3,"totalBytes":400,"offsetBytes":0}},
            {"id":"old-2","peer":"pc","incoming":false,"name":"other.pdf","status":"done","size":32}]
    })
}

fn page(v: &Value, cursor: &mut Cursor, width: usize, height: usize) -> Vec<String> {
    let rows = activity::groups(v);
    let pos = cursor.select(&rows, ZH);
    render::Page {
        rows: &rows,
        t: Screen {
            width,
            height,
            color: false,
            rich: false,
            live: true,
        },
        pos,
        cursor,
        v,
        l: ZH,
        live_only: false,
        connected: true,
    }
    .lines()
}

#[test]
fn one_send_one_row_and_independent_detail_controls() {
    let v = sample();
    let rows = activity::groups(&v);
    assert_eq!(rows.len(), 2);
    let mut c = Cursor::default();
    let summary = page(&v, &mut c, 86, 20).join("\n");
    assert!(summary.contains("2/3") && summary.contains("50.0%") && summary.contains("X 取消整批"));
    assert!(!summary.contains("one.bin") && !summary.contains("待接收.bin"));
    assert!(!summary.contains('\x1b'));
    c.key(Key::Cancel, &rows, 0, ZH, &v);
    assert!(c.pending.as_ref().unwrap().whole);
    assert!(c.key(Key::Enter, &rows, 0, ZH, &v).is_none());
    assert!(c.pending.is_none());
    c.key(Key::Enter, &rows, 0, ZH, &v);
    let detail = page(&v, &mut c, 86, 20).join("\n");
    assert!(
        detail.contains("one.bin") && detail.contains("待接收.bin") && detail.contains("等待中")
    );
    assert!(detail.contains("X 取消文件") && !detail.contains("other.pdf"));
    c.key(Key::Down, &rows, 0, ZH, &v);
    c.key(Key::Cancel, &rows, 0, ZH, &v);
    assert!(c.pending.is_none());
    c.key(Key::Up, &rows, 0, ZH, &v);
    c.key(Key::Cancel, &rows, 0, ZH, &v);
    let target = c.key(Key::Confirm, &rows, 0, ZH, &v).unwrap();
    assert_eq!(target.id, "new-1");
    assert!(!target.whole);
    c.key(Key::Back, &rows, 0, ZH, &v);
    assert!(c.detail.is_none());
}

#[test]
fn confirmation_does_not_follow_changed_jobs() {
    let mut v = sample();
    let mut cursor = Cursor::default();
    let rows = activity::groups(&v);
    cursor.select(&rows, ZH);
    cursor.key(Key::Cancel, &rows, 0, ZH, &v);
    v["jobs"][0]["id"] = json!("new-2");
    v["jobs"][0]["batch"]["index"] = json!(3);
    let rows = activity::groups(&v);
    let selected = cursor.select(&rows, ZH);
    assert!(cursor.key(Key::Confirm, &rows, selected, ZH, &v).is_none());
    assert!(cursor.pending.is_none());
    assert_eq!(rows[0].phase(2), "unknown");
}

#[test]
fn history_follows_new_activity_until_the_user_selects_an_entry() {
    let mut v = sample();
    let active = v["jobs"].take();
    let mut cursor = Cursor::default();
    cursor.select(&activity::groups(&v), ZH);
    v["jobs"] = active;
    let rows = activity::groups(&v);
    assert_eq!(cursor.select(&rows, ZH), 0);
    cursor.key(Key::Down, &rows, 0, ZH, &v);
    assert_eq!(cursor.select(&rows, ZH), 1);
}

#[test]
fn separate_peers_and_directions_and_bound_the_viewport() {
    let mut v = sample();
    for (peer, incoming) in [("pc", false), ("phone", true)] {
        let mut job = v["jobs"][0].clone();
        job["incoming"] = json!(incoming);
        job["peer"] = json!(peer);
        job["id"] = json!(format!("{peer}-2"));
        v["jobs"].as_array_mut().unwrap().push(job);
    }
    assert_eq!(activity::groups(&v).len(), 4);
    let mut cursor = Cursor::default();
    v["jobs"][0]["batch"]["count"] = json!(500);
    page(&v, &mut cursor, 80, 16);
    cursor.detail = Some(498);
    for width in [22, 38, 52, 74, 78, 100] {
        for height in [5, 12, 25] {
            let rows = page(&v, &mut cursor, width, height);
            assert!(rows.len() < height);
            assert!(
                rows.iter()
                    .all(|line| console::measure_text_width(line) <= width)
            );
            if height >= 12 {
                assert!(rows.iter().any(|line| line.contains("498")));
            }
        }
    }
}

#[test]
fn watch_only_keeps_new_results_briefly() {
    let mut v = sample();
    let mut tracker = Tracking::default();
    let now = Instant::now();
    tracker.update(&mut v, now);
    assert_eq!(tracker.rows(&v, true).len(), 1);
    let mut job = v["jobs"].as_array_mut().unwrap().pop().unwrap();
    job["status"] = json!("done");
    v["recent"].as_array_mut().unwrap().insert(0, job);
    tracker.update(&mut v, now + Duration::from_secs(1));
    assert_eq!(tracker.rows(&v, true).len(), 1);
    tracker.update(&mut v, now + Duration::from_secs(7));
    assert!(tracker.rows(&v, true).is_empty());
    assert_eq!(tracker.rows(&v, false).len(), 2);
}
