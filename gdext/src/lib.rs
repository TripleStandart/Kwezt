//! Kwezt core inside Godot. One class, `KweztCore`, with plain methods that take and return
//! strings (JSON for structured data), so the GDScript side stays simple and the rules stay
//! in Rust. Every write goes to the same ledger file the `kwezt` command uses, so the app and
//! the command line always agree.

use chrono::{Duration, Local, NaiveDate, TimeZone};
use godot::prelude::*;
use kwezt_core::capture;
use kwezt_core::grading::{grade, Outcome, Tables};
use kwezt_core::items::{self, Task};
use kwezt_core::ledger::{balance, now_ms, Event, Ledger};
use serde_json::{json, Map, Value};
use std::path::PathBuf;

struct KweztExtension;

#[gdextension]
unsafe impl ExtensionLibrary for KweztExtension {}

#[derive(GodotClass)]
#[class(base = RefCounted, init)]
pub struct KweztCore {
    dir: Option<PathBuf>,
    device: String,
    tables: Tables,
}

fn kwezt_today() -> NaiveDate {
    (Local::now().naive_local() - Duration::hours(4)).date()
}

fn local_day_of(ms: i64) -> NaiveDate {
    Local.timestamp_millis_opt(ms).single().map(|t| (t.naive_local() - Duration::hours(4)).date()).unwrap_or_else(kwezt_today)
}

fn day(s: &GString) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(&s.to_string(), "%Y-%m-%d").ok()
}

fn ok(v: Value) -> GString {
    let mut m = match v {
        Value::Object(m) => m,
        other => {
            let mut m = Map::new();
            m.insert("data".into(), other);
            m
        }
    };
    m.insert("ok".into(), true.into());
    GString::from(&Value::Object(m).to_string())
}

fn err(msg: impl std::fmt::Display) -> GString {
    GString::from(&json!({ "ok": false, "error": msg.to_string() }).to_string())
}

impl KweztCore {
    fn ledger(&self) -> Result<Ledger, String> {
        let dir = self.dir.as_ref().ok_or("call open() first")?;
        Ok(Ledger::new(dir.join("events.jsonl")))
    }

    /// Records misses for days that passed, then returns the current task list.
    fn load(&self) -> Result<(Ledger, Vec<Task>), String> {
        let ledger = self.ledger()?;
        let events = ledger.events().map_err(|e| e.to_string())?;
        let list = items::tasks(&events);
        let misses = items::settle(&list, &events, &self.device, kwezt_today(), now_ms(), local_day_of, &self.tables);
        if misses.is_empty() {
            return Ok((ledger, list));
        }
        for e in &misses {
            ledger.append(e).map_err(|e| e.to_string())?;
        }
        let list = items::tasks(&ledger.events().map_err(|e| e.to_string())?);
        Ok((ledger, list))
    }

    fn task_json(&self, t: &Task, today: NaiveDate) -> Value {
        let item = t.to_item();
        let done = grade(&item, Outcome::Done, &self.tables).ok();
        let missed = grade(&item, Outcome::Missed, &self.tables).ok();
        let current = t.current(today);
        let overdue = t.missed.keys().filter(|k| !t.done.contains_key(*k)).count();
        json!({
            "id": t.id,
            "short_id": t.short_id(),
            "title": t.title,
            "notes": t.notes,
            "tags": t.tags,
            "project": t.project,
            "estimate_minutes": t.estimate_minutes,
            "priority": t.priority,
            "due_day": t.due_day.map(|d| d.to_string()),
            "due_time": t.due_time.map(|x| x.format("%H:%M").to_string()),
            "next_day": current.as_ref().map(|(_, d)| d.to_string()),
            "repeating": t.repeat.is_some(),
            "reminders": t.reminders,
            "grade": done.as_ref().map(|g| g.grade.clone()),
            "favor": done.as_ref().map(|g| g.favor),
            "debt": missed.as_ref().filter(|g| g.punishable).map(|g| g.debt).unwrap_or(0),
            "overdue": overdue,
            "finished": t.is_finished(),
        })
    }

    fn append_all(&self, ledger: &Ledger, events: &[Event]) -> Result<(), String> {
        for e in events {
            ledger.append(e).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

#[godot_api]
impl KweztCore {
    /// Opens the data folder. Empty = the same folder the `kwezt` command uses on this computer.
    /// Returns `{"ok":true,"dir":...,"device":...}`.
    #[func]
    fn open(&mut self, data_dir: GString) -> GString {
        let dir = if data_dir.is_empty() {
            match std::env::var_os("KWEZT_DATA_DIR") {
                Some(d) => PathBuf::from(d),
                None => dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("kwezt"),
            }
        } else {
            PathBuf::from(data_dir.to_string())
        };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return err(format!("cannot create {}: {e}", dir.display()));
        }
        // Share the device id with the command line; keep every other setting untouched.
        let cfg_path = dir.join("config.json");
        let mut cfg: Map<String, Value> = std::fs::read_to_string(&cfg_path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let device = match cfg.get("device_id").and_then(Value::as_str) {
            Some(d) => d.to_string(),
            None => {
                let d = uuid_v4();
                cfg.insert("device_id".into(), d.clone().into());
                if let Ok(text) = serde_json::to_string_pretty(&cfg) {
                    let _ = std::fs::write(&cfg_path, text);
                }
                d
            }
        };
        self.device = device.clone();
        self.dir = Some(dir.clone());
        ok(json!({ "dir": dir.display().to_string(), "device": device }))
    }

    /// Today's Kwezt day, `YYYY-MM-DD` (days start at 04:00).
    #[func]
    fn today(&self) -> GString {
        GString::from(&kwezt_today().to_string())
    }

    /// Adds a task from a quick-capture line. Returns `{"ok":true,"task":{...},"unclear":[...]}`.
    #[func]
    fn add(&self, line: GString) -> GString {
        let run = || -> Result<GString, String> {
            let c = capture::parse(&line.to_string());
            if c.title.is_empty() {
                return Err("the task needs a name".into());
            }
            let (fields, unclear) = items::fields_from(&c, kwezt_today());
            let e = items::new_task_event(&self.device, fields);
            let ledger = self.ledger()?;
            ledger.append(&e).map_err(|e| e.to_string())?;
            let list = items::tasks(&ledger.events().map_err(|e| e.to_string())?);
            let kwezt_core::ledger::EventKind::ItemSet { item, .. } = &e.kind else { unreachable!() };
            let t = list.iter().find(|t| &t.id == item).ok_or("task not saved")?;
            Ok(ok(json!({ "task": self.task_json(t, kwezt_today()), "unclear": unclear })))
        };
        run().unwrap_or_else(err)
    }

    /// Edits a task with a quick-capture line (only typed parts change).
    #[func]
    fn edit(&self, id: GString, changes: GString) -> GString {
        let run = || -> Result<GString, String> {
            let (ledger, list) = self.load()?;
            let t = list.iter().find(|t| t.id == id.to_string()).ok_or("task not found")?;
            let (fields, unclear) = items::fields_from(&capture::parse(&changes.to_string()), kwezt_today());
            if fields.is_empty() {
                return Err("nothing to change".into());
            }
            ledger.append(&items::edit_event(&self.device, &t.id, fields)).map_err(|e| e.to_string())?;
            Ok(ok(json!({ "unclear": unclear })))
        };
        run().unwrap_or_else(err)
    }

    /// Clears due day, time, repeat and reminders of a task.
    #[func]
    fn clear_schedule(&self, id: GString) -> GString {
        let run = || -> Result<GString, String> {
            let ledger = self.ledger()?;
            let mut f = Map::new();
            for k in ["due_day", "due_time", "repeat"] {
                f.insert(k.into(), Value::Null);
            }
            f.insert("reminders".into(), json!([]));
            ledger.append(&items::edit_event(&self.device, &id.to_string(), f)).map_err(|e| e.to_string())?;
            Ok(ok(json!({})))
        };
        run().unwrap_or_else(err)
    }

    #[func]
    fn delete(&self, id: GString) -> GString {
        let run = || -> Result<GString, String> {
            let ledger = self.ledger()?;
            let mut f = Map::new();
            f.insert("deleted".into(), true.into());
            ledger.append(&items::edit_event(&self.device, &id.to_string(), f)).map_err(|e| e.to_string())?;
            Ok(ok(json!({})))
        };
        run().unwrap_or_else(err)
    }

    /// Finishes the current occurrence. Returns `{"ok":true,"favor":20,"late":false,"debt_cleared":0,"title":...}`.
    #[func]
    fn finish(&self, id: GString) -> GString {
        let run = || -> Result<GString, String> {
            let (ledger, list) = self.load()?;
            let t = list.iter().find(|t| t.id == id.to_string()).ok_or("task not found")?;
            let was_late = t.missed.keys().any(|k| !t.done.contains_key(k));
            let events = items::finish(t, &self.device, now_ms(), kwezt_today(), &self.tables)?;
            self.append_all(&ledger, &events)?;
            let mut favor = 0;
            let mut cleared = 0;
            for e in &events {
                match &e.kind {
                    kwezt_core::ledger::EventKind::TaskDone { favor: f, .. } => favor = *f,
                    kwezt_core::ledger::EventKind::DebtCleared { amount, .. } => cleared = *amount,
                    _ => {}
                }
            }
            Ok(ok(json!({ "title": t.title, "favor": favor, "late": was_late, "debt_cleared": cleared })))
        };
        run().unwrap_or_else(err)
    }

    /// Open tasks (not deleted, not finished), each with its next day and worth.
    #[func]
    fn tasks(&self) -> GString {
        let run = || -> Result<GString, String> {
            let (_, list) = self.load()?;
            let today = kwezt_today();
            let v: Vec<Value> = list.iter().filter(|t| !t.deleted && !t.is_finished()).map(|t| self.task_json(t, today)).collect();
            Ok(ok(json!({ "today": today.to_string(), "tasks": v })))
        };
        run().unwrap_or_else(err)
    }

    /// Calendar entries from `from` to `to` (inclusive, `YYYY-MM-DD`).
    #[func]
    fn agenda(&self, from: GString, to: GString) -> GString {
        let run = || -> Result<GString, String> {
            let (f, t) = (day(&from).ok_or("bad from date")?, day(&to).ok_or("bad to date")?);
            if (t - f).num_days() > 62 {
                return Err("at most about two months at a time".into());
            }
            let (_, list) = self.load()?;
            let entries: Vec<Value> = items::agenda(&list, f, t)
                .into_iter()
                .map(|e| {
                    json!({
                        "day": e.day.to_string(),
                        "time": e.time.map(|x| x.format("%H:%M").to_string()),
                        "id": e.task_id,
                        "title": e.title,
                        "done": e.done,
                        "missed": e.missed,
                        "repeating": e.repeating,
                    })
                })
                .collect();
            Ok(ok(json!({ "entries": entries })))
        };
        run().unwrap_or_else(err)
    }

    /// `{"ok":true,"favor":..,"debt":..,"xp":..,"done":..,"missed":..}`
    #[func]
    fn balance(&self) -> GString {
        let run = || -> Result<GString, String> {
            let (ledger, _) = self.load()?;
            let b = balance(&ledger.events().map_err(|e| e.to_string())?);
            Ok(ok(json!({ "favor": b.favor, "debt": b.debt, "xp": b.xp, "done": b.done, "missed": b.missed })))
        };
        run().unwrap_or_else(err)
    }

    /// Logs a finished timer or pomodoro session (`kind`: focus, break or timer).
    #[func]
    fn log_time(&self, id: GString, start_ms: i64, minutes: i64, kind: GString) -> GString {
        let run = || -> Result<GString, String> {
            if minutes <= 0 {
                return Ok(ok(json!({})));
            }
            let ledger = self.ledger()?;
            let item = (!id.is_empty()).then(|| id.to_string());
            let e = Event::new(&self.device, kwezt_core::ledger::EventKind::TimeLogged { item, start_ms, minutes, kind: kind.to_string() });
            ledger.append(&e).map_err(|e| e.to_string())?;
            Ok(ok(json!({})))
        };
        run().unwrap_or_else(err)
    }

    /// Minutes focused today (timer and focus sessions; breaks not counted).
    #[func]
    fn focus_minutes_today(&self) -> i64 {
        let Ok(ledger) = self.ledger() else { return 0 };
        let today = kwezt_today();
        ledger
            .events()
            .unwrap_or_default()
            .iter()
            .filter_map(|e| match &e.kind {
                kwezt_core::ledger::EventKind::TimeLogged { start_ms, minutes, kind, .. } if kind != "break" && local_day_of(*start_ms) == today => Some(*minutes),
                _ => None,
            })
            .sum()
    }

    /// Milliseconds since 1970 (for timers started in GDScript).
    #[func]
    fn now_ms(&self) -> i64 {
        now_ms()
    }
}

fn uuid_v4() -> String {
    uuid::Uuid::new_v4().to_string()
}
