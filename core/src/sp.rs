//! Super Productivity adapter (desktop): reads tasks through SP's Local REST API.
//!
//! SP stays the owner of its tasks: this module only reads (external apps are read-only by
//! default). Every event it creates has a fixed id built from the SP task id, so pulling
//! twice, or pulling on two synced computers, never pays or charges twice.
//!
//! - Finished leaf task (done on or after the connect time): `TaskDone`, id `sp:done:<task>`.
//! - Open task whose due day or deadline day has passed: `TaskMissed`, id
//!   `sp:missed:<task>:<day>`. Untagged tasks record the miss with 0 Debt.
//! - Finishing a task that was already charged as missed is a late finish: it pays half
//!   (5 × W) and clears the Debt that miss charged (id `sp:cleared:<task>`).

use crate::grading::{grade, Item, Kind, Outcome, Tables};
use crate::http;
use crate::ledger::{Event, EventKind};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fmt;

pub const DEFAULT_ADDR: &str = "127.0.0.1:3876";
/// A late finish pays this share of the on-time Favor (matches the habit fixtures).
pub const LATE_FACTOR: f64 = 0.5;

#[derive(Debug)]
pub enum SpError {
    /// Nothing answered: SP is closed or its REST API is switched off.
    NotRunning(String),
    /// SP refused the token.
    BadToken,
    /// SP answered with something unexpected.
    Api(String),
}

impl fmt::Display for SpError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            SpError::NotRunning(detail) => write!(
                f,
                "Super Productivity did not answer ({detail}). Open it and switch on \
                 Settings > Misc > Enable local REST API"
            ),
            SpError::BadToken => write!(
                f,
                "Super Productivity refused the token. Copy it again from Settings > Misc > Access Token \
                 and run kwezt sp connect <token>"
            ),
            SpError::Api(m) => write!(f, "Super Productivity answered unexpectedly: {m}"),
        }
    }
}

impl std::error::Error for SpError {}

/// One SP task, with only the fields Kwezt uses. Unknown fields are ignored.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SpTask {
    pub id: String,
    pub title: String,
    pub is_done: bool,
    pub done_on: Option<i64>,
    pub tag_ids: Vec<String>,
    /// Milliseconds.
    pub time_estimate: Option<f64>,
    pub due_day: Option<String>,
    pub deadline_day: Option<String>,
    pub sub_task_ids: Vec<String>,
    pub parent_id: Option<String>,
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub tasks: Vec<SpTask>,
    /// Tag id -> tag title.
    pub tags: HashMap<String, String>,
}

impl SpTask {
    /// Parent tasks only sum up their subtasks, so only leaf tasks earn or cost anything.
    pub fn is_leaf(&self) -> bool {
        self.sub_task_ids.is_empty()
    }

    /// The day this task is due: the deadline if it has one, otherwise the planned day.
    pub fn due(&self) -> Option<&str> {
        self.deadline_day.as_deref().or(self.due_day.as_deref()).filter(|d| is_day(d))
    }

    pub fn to_item(&self, tags: &HashMap<String, String>) -> Item {
        Item {
            kind: Kind::Task,
            title: self.title.clone(),
            tags: self.tag_ids.iter().filter_map(|id| tags.get(id).cloned()).collect(),
            estimate_minutes: self
                .time_estimate
                .filter(|ms| *ms > 0.0)
                .map(|ms| ((ms / 60_000.0).round() as u32).max(1)),
            priority: None,
            r#override: None,
        }
    }
}

fn is_day(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10 && b[4] == b'-' && b[7] == b'-' && s.chars().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

fn get(addr: &str, token: &str, path: &str) -> Result<Value, SpError> {
    let auth = format!("Bearer {token}");
    let r = http::request(addr, "GET", path, &[("Authorization", &auth)], None)
        .map_err(|e| SpError::NotRunning(e.to_string()))?;
    if r.status == 401 || r.status == 403 {
        return Err(SpError::BadToken);
    }
    let v: Value = serde_json::from_str(&r.body)
        .map_err(|_| SpError::Api(format!("HTTP {} with a body that is not JSON", r.status)))?;
    if v.get("ok") == Some(&Value::Bool(true)) {
        return Ok(v.get("data").cloned().unwrap_or(Value::Null));
    }
    let code = v.pointer("/error/code").and_then(Value::as_str).unwrap_or("");
    if code == "UNAUTHORIZED" {
        return Err(SpError::BadToken);
    }
    let msg = v.pointer("/error/message").and_then(Value::as_str).unwrap_or("no message");
    Err(SpError::Api(format!("HTTP {} {code} {msg}", r.status)))
}

/// Reads all tasks (open, done and archived) and tag names from SP.
pub fn fetch(addr: &str, token: &str) -> Result<Snapshot, SpError> {
    let tasks: Vec<SpTask> = serde_json::from_value(get(addr, token, "/tasks?includeDone=true&source=all")?)
        .map_err(|e| SpError::Api(format!("task list: {e}")))?;
    let mut tags = HashMap::new();
    if let Value::Array(list) = get(addr, token, "/tags")? {
        for t in list {
            if let (Some(id), Some(title)) = (t.get("id").and_then(Value::as_str), t.get("title").and_then(Value::as_str)) {
                tags.insert(id.to_string(), title.to_string());
            }
        }
    }
    Ok(Snapshot { tasks, tags })
}

/// The time window a pull looks at. Days are Kwezt days (`YYYY-MM-DD`, starting 04:00 local).
#[derive(Debug, Clone)]
pub struct Window {
    /// Connect time: anything finished earlier is history, not a reward.
    pub since_ms: i64,
    /// Kwezt day of the connect time: misses on earlier days are ignored.
    pub since_day: String,
    /// Today's Kwezt day: a task due before today and still open is missed.
    pub today: String,
    pub now_ms: i64,
}

/// Works out the new events for this snapshot. Pure: it reads nothing and writes nothing.
pub fn plan(snap: &Snapshot, existing: &[Event], device: &str, win: &Window, tables: &Tables) -> Vec<Event> {
    let mut known: HashSet<String> = existing.iter().map(|e| e.id.clone()).collect();
    let mut out: Vec<Event> = Vec::new();
    let mut new_ids: Vec<String> = Vec::new();

    for t in snap.tasks.iter().filter(|t| t.is_leaf() && !t.id.is_empty()) {
        let item = t.to_item(&snap.tags);
        let source = Some(format!("sp:{}", t.id));
        let done_id = format!("sp:done:{}", t.id);

        if t.is_done {
            let Some(done_on) = t.done_on else { continue };
            if done_on < win.since_ms || known.contains(&done_id) {
                continue;
            }
            let Ok(g) = grade(&item, Outcome::Done, tables) else { continue };
            // Debt still standing from earlier misses of this task (plus any planned now).
            let miss_prefix = format!("sp:missed:{}:", t.id);
            let missed_debt: i64 = existing
                .iter()
                .chain(out.iter())
                .filter(|e| e.id.starts_with(&miss_prefix))
                .map(|e| match &e.kind {
                    EventKind::TaskMissed { debt, .. } => *debt,
                    _ => 0,
                })
                .sum();
            let was_missed = existing.iter().chain(out.iter()).any(|e| e.id.starts_with(&miss_prefix));
            let favor = if was_missed { (g.favor as f64 * LATE_FACTOR + 0.5 + 1e-9).floor() as i64 } else { g.favor };
            out.push(Event::with_id(
                done_id.clone(),
                device,
                done_on,
                EventKind::TaskDone { title: t.title.clone(), grade: g.grade.clone(), favor, source: source.clone(), buffs: vec![] },
            ));
            new_ids.push(done_id);
            let cleared_id = format!("sp:cleared:{}", t.id);
            if missed_debt > 0 && !known.contains(&cleared_id) {
                out.push(Event::with_id(
                    cleared_id.clone(),
                    device,
                    done_on,
                    EventKind::DebtCleared { amount: missed_debt, reason: format!("finished late: {}", t.title) },
                ));
                new_ids.push(cleared_id);
            }
        } else if let Some(day) = t.due() {
            if day >= win.today.as_str() || day < win.since_day.as_str() || known.contains(&done_id) {
                continue;
            }
            let id = format!("sp:missed:{}:{day}", t.id);
            if known.contains(&id) {
                continue;
            }
            let Ok(g) = grade(&item, Outcome::Missed, tables) else { continue };
            out.push(Event::with_id(
                id.clone(),
                device,
                win.now_ms,
                EventKind::TaskMissed { title: t.title.clone(), grade: g.grade.clone(), debt: g.debt, source },
            ));
            new_ids.push(id);
        }
        known.extend(new_ids.drain(..));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn task(id: &str, title: &str) -> SpTask {
        SpTask { id: id.into(), title: title.into(), ..Default::default() }
    }

    fn win() -> Window {
        // since: 2026-12-01 12:00 UTC; today: 2026-12-05.
        Window { since_ms: 1_796_126_400_000, since_day: "2026-12-01".into(), today: "2026-12-05".into(), now_ms: 1_796_500_000_000 }
    }

    fn snap(tasks: Vec<SpTask>) -> Snapshot {
        let tags = [("t1", "hard"), ("t2", "Home")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        Snapshot { tasks, tags }
    }

    #[test]
    fn done_task_pays_once() {
        let mut t = task("a", "Fix bike");
        t.is_done = true;
        t.done_on = Some(win().since_ms + 1000);
        t.tag_ids = vec!["t1".into(), "t2".into()];
        t.time_estimate = Some(30.0 * 60_000.0);
        let s = snap(vec![t]);
        let tables = Tables::default();
        let first = plan(&s, &[], "dev", &win(), &tables);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].id, "sp:done:a");
        // hard (3) x 30 min (1.25) x no priority (1) = 3.75 -> 38 Favor
        assert!(matches!(&first[0].kind, EventKind::TaskDone { favor: 38, grade, .. } if grade == "hard"));
        assert!(plan(&s, &first, "dev", &win(), &tables).is_empty(), "second pull must not pay again");
    }

    #[test]
    fn history_and_parents_are_ignored() {
        let mut old = task("old", "Done last week");
        old.is_done = true;
        old.done_on = Some(win().since_ms - 1);
        let mut parent = task("p", "Parent");
        parent.is_done = true;
        parent.done_on = Some(win().since_ms + 5);
        parent.sub_task_ids = vec!["c".into()];
        let mut undated_done = task("u", "No done time");
        undated_done.is_done = true;
        assert!(plan(&snap(vec![old, parent, undated_done]), &[], "dev", &win(), &Tables::default()).is_empty());
    }

    #[test]
    fn overdue_task_is_missed_once_per_day() {
        let mut t = task("m", "Tax return");
        t.tag_ids = vec!["t1".into()];
        t.due_day = Some("2026-12-03".into());
        let mut today = task("n", "Due today");
        today.tag_ids = vec!["t1".into()];
        today.due_day = Some("2026-12-05".into());
        let mut before = task("o", "Due before connecting");
        before.due_day = Some("2026-11-30".into());
        let s = snap(vec![t, today, before]);
        let tables = Tables::default();
        let ev = plan(&s, &[], "dev", &win(), &tables);
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].id, "sp:missed:m:2026-12-03");
        assert!(matches!(ev[0].kind, EventKind::TaskMissed { debt: 18, .. })); // 6 x 3
        assert!(plan(&s, &ev, "dev", &win(), &tables).is_empty());
    }

    #[test]
    fn deadline_beats_planned_day_and_untagged_costs_nothing() {
        let mut t = task("d", "Call bank");
        t.due_day = Some("2026-12-04".into());
        t.deadline_day = Some("2026-12-06".into());
        assert!(plan(&snap(vec![t.clone()]), &[], "dev", &win(), &Tables::default()).is_empty());
        t.deadline_day = Some("2026-12-02".into());
        let ev = plan(&snap(vec![t]), &[], "dev", &win(), &Tables::default());
        assert_eq!(ev[0].id, "sp:missed:d:2026-12-02");
        assert!(matches!(ev[0].kind, EventKind::TaskMissed { debt: 0, .. }));
    }

    #[test]
    fn late_finish_pays_half_and_clears_debt() {
        let mut t = task("l", "Tax return");
        t.tag_ids = vec!["t1".into()];
        t.due_day = Some("2026-12-03".into());
        let tables = Tables::default();
        let missed = plan(&snap(vec![t.clone()]), &[], "dev", &win(), &tables);
        t.is_done = true;
        t.done_on = Some(win().now_ms + 10);
        let ev = plan(&snap(vec![t]), &missed, "dev", &win(), &tables);
        assert_eq!(ev.len(), 2);
        assert!(matches!(ev[0].kind, EventKind::TaskDone { favor: 15, .. })); // half of 30
        assert!(matches!(ev[1].kind, EventKind::DebtCleared { amount: 18, .. }));
        let mut all = missed.clone();
        all.extend(ev);
        let b = crate::ledger::balance(&all);
        assert_eq!((b.favor, b.debt), (15, 0));
    }

    /// A one-shot fake SP server: answers each expected path with the given status and body.
    fn fake_server(routes: Vec<(&'static str, u16, String)>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        std::thread::spawn(move || {
            for (path, status, body) in routes {
                let (mut s, _) = l.accept().unwrap();
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                assert!(req.starts_with(&format!("GET {path} ")), "unexpected request: {req}");
                assert!(req.contains("Authorization: Bearer tok"));
                let reply = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                s.write_all(reply.as_bytes()).unwrap();
            }
        });
        addr
    }

    #[test]
    fn fetch_reads_tasks_and_tags() {
        let tasks = r#"{"ok":true,"data":[{"id":"a","title":"Fix bike","isDone":false,"tagIds":["t1"],"timeEstimate":1800000,"dueDay":"2026-12-03","subTaskIds":[],"parentId":null,"projectId":"INBOX","notes":"x","timeSpent":0}]}"#;
        let tags = r#"{"ok":true,"data":[{"id":"t1","title":"hard","color":"white"}]}"#;
        let addr = fake_server(vec![("/tasks?includeDone=true&source=all", 200, tasks.into()), ("/tags", 200, tags.into())]);
        let s = fetch(&addr, "tok").unwrap();
        assert_eq!(s.tasks.len(), 1);
        let item = s.tasks[0].to_item(&s.tags);
        assert_eq!(item.tags, vec!["hard".to_string()]);
        assert_eq!(item.estimate_minutes, Some(30));
    }

    #[test]
    fn fetch_explains_a_bad_token() {
        let body = r#"{"ok":false,"error":{"code":"UNAUTHORIZED","message":"Invalid token"}}"#;
        let addr = fake_server(vec![("/tasks?includeDone=true&source=all", 401, body.into())]);
        assert!(matches!(fetch(&addr, "tok"), Err(SpError::BadToken)));
    }

    #[test]
    fn fetch_explains_when_sp_is_closed() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        drop(l);
        assert!(matches!(fetch(&addr, "tok"), Err(SpError::NotRunning(_))));
    }
}
