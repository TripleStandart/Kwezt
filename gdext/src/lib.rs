//! Kwezt core inside Godot. One class, `KweztCore`, with plain methods that take and return
//! strings (JSON for structured data), so the GDScript side stays simple and the rules stay
//! in Rust. Every write goes to the same ledger file the `kwezt` command uses, so the app and
//! the command line always agree.

use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone};
use godot::prelude::*;
use kwezt_core::capture;
use kwezt_core::grading::{grade, Outcome, Tables};
use kwezt_core::items::{self, Task};
use kwezt_core::rewards;
use kwezt_core::ledger::{balance, now_ms, Event, Ledger};
use serde_json::{json, Map, Value};
use std::path::PathBuf;

struct KweztExtension;

fn async_results() -> &'static std::sync::Mutex<std::collections::HashMap<String, String>> {
    static R: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, String>>> = std::sync::OnceLock::new();
    R.get_or_init(Default::default)
}

#[gdextension]
unsafe impl ExtensionLibrary for KweztExtension {}

#[derive(GodotClass)]
#[class(base = RefCounted, init)]
pub struct KweztCore {
    dir: Option<PathBuf>,
    device: String,
    tables: Tables,
    /// The parsed ledger, reused while the file is unchanged (size and modified time). Most
    /// screens call several methods in a row; parsing once instead of each time keeps them fast.
    cache: std::cell::RefCell<Option<(u64, std::time::SystemTime, std::rc::Rc<Vec<Event>>)>>,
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
    /// Every event, parsed once per change of the ledger file.
    fn events(&self, ledger: &Ledger) -> Result<std::rc::Rc<Vec<Event>>, String> {
        let meta = std::fs::metadata(&ledger.path).ok();
        let stamp = meta.as_ref().map(|m| (m.len(), m.modified().unwrap_or(std::time::UNIX_EPOCH)));
        if let (Some((len, at)), Some((clen, cat, ev))) = (stamp, self.cache.borrow().as_ref()) {
            if len == *clen && at == *cat {
                return Ok(ev.clone());
            }
        }
        let ev = std::rc::Rc::new(ledger.events().map_err(|e| e.to_string())?);
        if let Some((len, at)) = stamp {
            // The ledger only ever grows (appends), so a change always changes the size.
            *self.cache.borrow_mut() = Some((len, at, ev.clone()));
        }
        Ok(ev)
    }

    fn ledger(&self) -> Result<Ledger, String> {
        let dir = self.dir.as_ref().ok_or("call open() first")?;
        Ok(Ledger::new(dir.join("events.jsonl")))
    }

    /// Records misses for days that passed, then returns the current task list.
    fn load(&self) -> Result<(Ledger, Vec<Task>), String> {
        let ledger = self.ledger()?;
        let events = self.events(&ledger)?;
        let list = items::tasks(&events);
        let mut misses = items::settle(&list, &events, &self.device, kwezt_today(), now_ms(), local_day_of, &self.tables);
        // Bad habits: pay clean days and milestones, charge opted-in Debt (fixed ids).
        misses.extend(kwezt_core::bad::settle(&events, &self.device, now_ms(), kwezt_today(), &self.tables, &mut rewards::Rng::from_entropy()));
        if misses.is_empty() {
            return Ok((ledger, list));
        }
        for e in &misses {
            ledger.append(e).map_err(|e| e.to_string())?;
        }
        let list = items::tasks(&self.events(&ledger)?);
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
            "habit": t.habit,
            "streak": t.streak(today).0,
            "best_streak": t.streak(today).1,
            "streak_bonus_pct": ((items::streak_bonus(t, today) - 1.0) * 100.0).round() as i64,
            "done_today": t.occurrences(today, today).iter().any(|(k, _)| t.done.contains_key(k)),
            "per_day": t.needed(),
            "reps_today": t.occurrences(today, today).iter().map(|(k, _)| t.reps_of(k)).max().unwrap_or(0),
            "repeat_text": t.repeat.as_ref().map(items::describe_repeat),
            "repeat_word": t.repeat.as_ref().map(repeat_word),
        })
    }

    fn append_all(&self, ledger: &Ledger, events: &[Event]) -> Result<(), String> {
        for e in events {
            ledger.append(e).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

/// The capture word for a repeat (`daily`, `weekdays`, `mon,thu`, `2w`, `after-weekly`), so the
/// editor can show the right choice and the line preview matches what you could type.
fn repeat_word(r: &items::Repeat) -> String {
    use kwezt_core::habits::Unit;
    let base = if !r.on.is_empty() {
        if r.on.len() == 5 && ["mon", "tue", "wed", "thu", "fri"].iter().all(|d| r.on.iter().any(|x| x == d)) {
            "weekdays".to_string()
        } else {
            r.on.join(",")
        }
    } else {
        let (word, letter) = match r.unit {
            Unit::Day => ("daily", "d"),
            Unit::Week => ("weekly", "w"),
            Unit::Month => ("monthly", "m"),
            Unit::Year => ("yearly", "y"),
        };
        if r.n == 1 { word.to_string() } else { format!("{}{letter}", r.n) }
    };
    if r.after_done { format!("after-{base}") } else { base }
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

    /// Device sync and profile commands (`init`, `status`, `pair_start`, `join`, `sync_once`,
    /// `set_auto_sync`, ...; see kwezt_core::app_api). JSON in, JSON out. On the desktop the
    /// "Your devices" card uses this; on Android the same commands go through the Java plugin.
    #[func]
    fn api(&self, cmd: GString, arg: GString) -> GString {
        GString::from(kwezt_core::app_api::call(&cmd.to_string(), &arg.to_string()).as_str())
    }

    /// Runs a slow command (`join`, `sync_once`) on a background thread. Poll [`api_result`].
    #[func]
    fn api_async(&self, cmd: GString, arg: GString) {
        let (cmd, arg) = (cmd.to_string(), arg.to_string());
        async_results().lock().unwrap_or_else(|p| p.into_inner()).insert(cmd.clone(), json!({"ok": true, "running": true}).to_string());
        std::thread::spawn(move || {
            let out = kwezt_core::app_api::call(&cmd, &arg);
            async_results().lock().unwrap_or_else(|p| p.into_inner()).insert(cmd, out);
        });
    }

    /// The last result of [`api_async`] for this command: `{"running":true}` while it runs,
    /// empty if it never ran.
    #[func]
    fn api_result(&self, cmd: GString) -> GString {
        let r = async_results().lock().unwrap_or_else(|p| p.into_inner()).get(&cmd.to_string()).cloned().unwrap_or_default();
        GString::from(r.as_str())
    }

    // ------------------------------------------------------------ synced settings and views

    /// A synced setting as JSON text ("" when never set). Settings travel with sync like tasks.
    #[func]
    fn setting(&self, name: GString) -> GString {
        let Ok(ledger) = self.ledger() else { return GString::new() };
        let events = self.events(&ledger).unwrap_or_default();
        match kwezt_core::views::settings(&events).get(&name.to_string()) {
            Some(v) if !v.is_null() => GString::from(&v.to_string()),
            _ => GString::new(),
        }
    }

    /// Saves a synced setting (`json` = any JSON; "null" removes it). Returns {"ok":true}.
    #[func]
    fn set_setting(&self, name: GString, json_text: GString) -> GString {
        let run = || -> Result<GString, String> {
            let v: Value = serde_json::from_str(&json_text.to_string()).map_err(|e| e.to_string())?;
            let ledger = self.ledger()?;
            ledger.append(&kwezt_core::views::setting_event(&self.device, &name.to_string(), v)).map_err(|e| e.to_string())?;
            Ok(ok(json!({})))
        };
        run().unwrap_or_else(err)
    }

    /// The saved views (or the starting ones): {"ok":true,"views":[{name, tags, sort, group, ...}]}.
    #[func]
    fn views(&self) -> GString {
        let saved = self.setting(GString::from("views")).to_string();
        let list: Vec<kwezt_core::views::ViewSpec> = serde_json::from_str(&saved).unwrap_or_else(|_| kwezt_core::views::default_views());
        ok(json!({ "views": list }))
    }

    /// Applies a view (JSON of a ViewSpec): {"ok":true,"groups":[{"name":"Home","tasks":[task...]}],"count":N}.
    #[func]
    fn view(&self, spec_json: GString) -> GString {
        let run = || -> Result<GString, String> {
            let spec: kwezt_core::views::ViewSpec = serde_json::from_str(&spec_json.to_string()).map_err(|e| e.to_string())?;
            let (_, list) = self.load()?;
            let today = kwezt_today();
            let worth = |t: &Task| grade(&t.to_item(), Outcome::Done, &self.tables).map(|g| g.favor).unwrap_or(0);
            let groups = kwezt_core::views::apply(&list, &spec, today, &worth);
            let count: usize = groups.iter().map(|g| g.tasks.len()).sum();
            let out: Vec<Value> = groups.iter().map(|g| json!({ "name": g.name, "tasks": g.tasks.iter().map(|t| self.task_json(t, today)).collect::<Vec<_>>() })).collect();
            Ok(ok(json!({ "groups": out, "count": count })))
        };
        run().unwrap_or_else(err)
    }

    /// Tags and projects on open tasks: {"ok":true,"tags":[["home",3]],"projects":[["Work",2]]}.
    #[func]
    fn tags(&self) -> GString {
        let run = || -> Result<GString, String> {
            let (_, list) = self.load()?;
            let (tags, projects) = kwezt_core::views::tags_and_projects(&list);
            Ok(ok(json!({ "tags": tags, "projects": projects })))
        };
        run().unwrap_or_else(err)
    }

    /// Progress for the last `days` days: a heatmap per habit ("d" done, "p" partly, "m" missed,
    /// "o" open today, "-" not due), totals per day and for the last 7 days.
    #[func]
    fn progress(&self, days: i64) -> GString {
        let run = || -> Result<GString, String> {
            let (ledger, list) = self.load()?;
            let events = self.events(&ledger)?;
            let p = kwezt_core::progress::progress(&list, &events, kwezt_today(), days.clamp(7, 400) as u32);
            Ok(ok(serde_json::to_value(p).map_err(|e| e.to_string())?))
        };
        run().unwrap_or_else(err)
    }

    // ------------------------------------------------------------ reminders on a computer

    /// Shows reminders that are due now and not shown yet on this device. `notify_os`: also as
    /// a desktop notification. Returns {"ok":true,"fired":[{"title":..,"body":..,"task_id":..}]}.
    #[func]
    fn remind_tick(&self, notify_os: bool) -> GString {
        let run = || -> Result<GString, String> {
            let dir = self.dir.clone().ok_or("call open() first")?;
            let (_, list) = self.load()?;
            let fired: Vec<Value> = kwezt_core::reminders::fire_due(&list, &dir, notify_os)
                .into_iter()
                .map(|(r, body)| json!({ "title": r.title, "body": body, "task_id": r.task_id }))
                .collect();
            Ok(ok(json!({ "fired": fired })))
        };
        run().unwrap_or_else(err)
    }

    /// {"ok":true,"installed":bool,"running":bool,"next":{"title":..,"at":"Thu 03 Dec 18:00"}|null}
    #[func]
    fn remind_status(&self) -> GString {
        let run = || -> Result<GString, String> {
            let dir = self.dir.clone().ok_or("call open() first")?;
            let (_, list) = self.load()?;
            let next = items::next_reminder(&list, Local::now().naive_local())
                .map(|r| json!({ "title": r.title, "at": r.fire_at.format("%a %d %b %H:%M").to_string() }));
            Ok(ok(json!({
                "installed": kwezt_core::reminders::installed(),
                "running": kwezt_core::reminders::watcher_pid(&dir).is_some(),
                "next": next,
            })))
        };
        run().unwrap_or_else(err)
    }

    /// Turns reminders while the app is closed on or off. `exe`: the `kwezt` command that ships
    /// next to the app. Returns {"ok":true} or {"ok":false,"error":...}.
    #[func]
    fn remind_background(&self, on: bool, exe: GString) -> GString {
        let run = || -> Result<GString, String> {
            let dir = self.dir.clone().ok_or("call open() first")?;
            if on {
                let exe = PathBuf::from(exe.to_string());
                if !exe.exists() {
                    return Err(format!("the kwezt command is missing next to the app ({})", exe.display()));
                }
                kwezt_core::reminders::install(&exe, Some(&dir))?;
                kwezt_core::reminders::notify("Kwezt reminders are on", "Reminders now arrive here, also when Kwezt is closed.");
            } else {
                kwezt_core::reminders::uninstall(&dir);
            }
            Ok(ok(json!({})))
        };
        run().unwrap_or_else(err)
    }

    /// Shows a desktop notification now (for "Send a test reminder"). Returns {"ok":true,"shown":bool}.
    #[func]
    fn notify(&self, title: GString, body: GString) -> GString {
        ok(json!({ "shown": kwezt_core::reminders::notify(&title.to_string(), &body.to_string()) }))
    }

    /// Today's Kwezt day, `YYYY-MM-DD` (days start at 04:00).
    #[func]
    fn today(&self) -> GString {
        GString::from(&kwezt_today().to_string())
    }

    /// Adds a task from a quick-capture line. Returns `{"ok":true,"task":{...},"unclear":[...]}`.
    /// Explains each word of a quick-add line for live colouring:
    /// {"ok":true,"tokens":[{"text":"@fri","kind":"day","ok":true,"meaning":"Fri 4 Dec"}]}
    #[func]
    fn explain(&self, line: GString) -> GString {
        ok(json!({ "tokens": items::explain(&line.to_string(), kwezt_today()) }))
    }

    /// Favor and Debt a task would be worth: {"ok":true,"favor":20,"debt":12}.
    /// `json`: {"grade":"medium","estimate_minutes":30,"priority":2} (all optional).
    #[func]
    fn worth(&self, json_text: GString) -> GString {
        let run = || -> Result<GString, String> {
            let v: Value = serde_json::from_str(&json_text.to_string()).map_err(|e| e.to_string())?;
            let item = kwezt_core::grading::Item {
                kind: kwezt_core::grading::Kind::Task,
                title: String::new(),
                tags: v.get("grade").and_then(|g| g.as_str()).map(|g| vec![g.to_string()]).unwrap_or_default(),
                estimate_minutes: v.get("estimate_minutes").and_then(|x| x.as_u64()).map(|x| x as u32),
                priority: v.get("priority").and_then(|x| x.as_u64()).map(|x| x as u8),
                r#override: None,
            };
            let d = grade(&item, Outcome::Done, &self.tables).map_err(|e| e.to_string())?;
            let m = grade(&item, Outcome::Missed, &self.tables).map_err(|e| e.to_string())?;
            Ok(ok(json!({ "favor": d.favor, "debt": if m.punishable { m.debt } else { 0 }, "grade": d.grade })))
        };
        run().unwrap_or_else(err)
    }

    /// Saves a task from the editor. `id` empty = new task. `json` fields (each optional, null
    /// clears it): title, due_day "YYYY-MM-DD", due_time "HH:MM", repeat (a capture word such as
    /// "weekly"), reminders [minutes before], grade (trivial..epic), priority 1-4,
    /// estimate_minutes, habit. Returns {"ok":true,"id":"..."}.
    #[func]
    fn save(&self, id: GString, json_text: GString) -> GString {
        let run = || -> Result<GString, String> {
            let v: Map<String, Value> = serde_json::from_str(&json_text.to_string()).map_err(|e| e.to_string())?;
            let (ledger, list) = self.load()?;
            let existing = if id.is_empty() { None } else { Some(list.iter().find(|t| t.id == id.to_string()).ok_or("task not found")?) };
            let mut f = Map::new();
            for (k, val) in &v {
                match k.as_str() {
                    "title" => {
                        let t = val.as_str().unwrap_or("").trim().to_string();
                        if t.is_empty() {
                            return Err("the task needs a name".into());
                        }
                        f.insert("title".into(), t.into());
                    }
                    "due_day" | "due_time" | "priority" | "estimate_minutes" | "habit" | "reminders" | "per_day" => {
                        f.insert(k.clone(), val.clone());
                    }
                    "repeat" => match val.as_str() {
                        None | Some("") => {
                            f.insert("repeat".into(), Value::Null);
                        }
                        Some(w) => {
                            let r = items::parse_repeat(w).ok_or(format!("repeat not understood: {w}"))?;
                            f.insert("repeat".into(), serde_json::to_value(r).map_err(|e| e.to_string())?);
                        }
                    },
                    "project" => {
                        let p = val.as_str().map(|p| p.trim().trim_start_matches('+').to_string()).filter(|p| !p.is_empty());
                        f.insert("project".into(), p.map(Value::from).unwrap_or(Value::Null));
                    }
                    _ => {}
                }
            }
            // Tags: the difficulty word stays first, then the person's own tags.
            if v.contains_key("grade") || v.contains_key("tags") {
                let old: Vec<String> = existing.map(|t| t.tags.clone()).unwrap_or_default();
                let grade_word = match v.get("grade") {
                    Some(g) => g.as_str().filter(|g| items::GRADE_WORDS.contains(g)).map(str::to_string),
                    None => old.iter().find(|t| items::GRADE_WORDS.contains(&t.as_str())).cloned(),
                };
                let mut own: Vec<String> = match v.get("tags").and_then(Value::as_array) {
                    Some(list) => list
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|t| t.trim().trim_start_matches('#').to_lowercase())
                        .filter(|t| !t.is_empty() && !t.contains(char::is_whitespace) && !items::GRADE_WORDS.contains(&t.as_str()))
                        .collect(),
                    None => old.iter().filter(|t| !items::GRADE_WORDS.contains(&t.as_str())).cloned().collect(),
                };
                own.dedup();
                let mut tags: Vec<String> = grade_word.into_iter().collect();
                for t in own {
                    if !tags.contains(&t) {
                        tags.push(t);
                    }
                }
                f.insert("tags".into(), json!(tags));
            }
            if existing.is_none() && !f.contains_key("title") {
                return Err("the task needs a name".into());
            }
            // A repeating task needs a first day; take today when none was chosen.
            let has_repeat = f.get("repeat").is_some_and(|r| !r.is_null()) || (existing.is_some_and(|t| t.repeat.is_some()) && !f.contains_key("repeat"));
            let has_day = match f.get("due_day") {
                Some(d) => !d.is_null(),
                None => existing.is_some_and(|t| t.due_day.is_some()),
            };
            if has_repeat && !has_day {
                f.insert("due_day".into(), kwezt_today().to_string().into());
            }
            if f.is_empty() {
                return Err("nothing to change".into());
            }
            let e = match existing {
                Some(t) => items::edit_event(&self.device, &t.id, f),
                None => items::new_task_event(&self.device, f),
            };
            let kwezt_core::ledger::EventKind::ItemSet { item, .. } = &e.kind else { unreachable!() };
            let item = item.clone();
            ledger.append(&e).map_err(|e| e.to_string())?;
            Ok(ok(json!({ "id": item })))
        };
        run().unwrap_or_else(err)
    }

    /// One task by id, in the same shape as tasks() (finished ones included).
    #[func]
    fn task(&self, id: GString) -> GString {
        let run = || -> Result<GString, String> {
            let (_, list) = self.load()?;
            let t = list.iter().find(|t| t.id == id.to_string()).ok_or("task not found")?;
            Ok(ok(json!({ "task": self.task_json(t, kwezt_today()) })))
        };
        run().unwrap_or_else(err)
    }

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

    /// Finishes the current occurrence with every reward: buffs, a chest, level-up chests.
    /// Returns `{"ok":true,"favor":20,"base":15,"buffs":[..],"late":false,"debt_cleared":0,
    /// "chest":{"id","tier"},"level_before":2,"level":3,"level_title":..,"xp":..,"floor":..,"next":..}`.
    #[func]
    fn finish(&self, id: GString) -> GString {
        let run = || -> Result<GString, String> {
            let (ledger, list) = self.load()?;
            let t = list.iter().find(|t| t.id == id.to_string()).ok_or("task not found")?;
            let events = self.events(&ledger)?;
            let mut rng = rewards::Rng::from_entropy();
            let (new, summary) = rewards::finish(t, &list, &events, &self.device, now_ms(), kwezt_today(), &self.tables, &mut rng)?;
            self.append_all(&ledger, &new)?;
            Ok(ok(summary))
        };
        run().unwrap_or_else(err)
    }

    /// Bad-habit commands (see kwezt_core::bad::api): list, save, delete, slip, undo, urge.
    #[func]
    fn bad(&self, cmd: GString, arg: GString) -> GString {
        let run = || -> Result<GString, String> {
            let (ledger, _) = self.load()?;
            let events = self.events(&ledger)?;
            let a: Value = if arg.is_empty() { json!({}) } else { serde_json::from_str(&arg.to_string()).map_err(|e| e.to_string())? };
            let (reply, new) = kwezt_core::bad::api(&cmd.to_string(), &a, &events, &self.device, now_ms(), kwezt_today(), &self.tables)?;
            self.append_all(&ledger, &new)?;
            Ok(ok(reply))
        };
        run().unwrap_or_else(err)
    }

    /// Rewards commands (see kwezt_core::rewards::api): summary, shop, buy, redeem, ransom,
    /// open, play, equip, save_shop, badges, stats, buffs, catch_up. `arg` is JSON.
    #[func]
    fn rewards(&self, cmd: GString, arg: GString) -> GString {
        let run = || -> Result<GString, String> {
            let (ledger, list) = self.load()?;
            let events = self.events(&ledger)?;
            let a: Value = if arg.is_empty() { json!({}) } else { serde_json::from_str(&arg.to_string()).map_err(|e| e.to_string())? };
            let ctx = rewards::Ctx { events: &events, list: &list, device: &self.device, now_ms: now_ms(), today: kwezt_today() };
            let mut rng = rewards::Rng::from_entropy();
            let (reply, new) = rewards::api(&cmd.to_string(), &a, &ctx, &mut rng)?;
            self.append_all(&ledger, &new)?;
            Ok(ok(reply))
        };
        run().unwrap_or_else(err)
    }

    /// Open tasks, most urgent first: `{"ok":true,"focus":[{"id","title","urgency","day","time","priority","repeating"}]}`.
    /// `urgency` is overdue, today, important, soon or later.
    #[func]
    fn focus(&self) -> GString {
        let run = || -> Result<GString, String> {
            let (_, list) = self.load()?;
            let v: Vec<Value> = items::focus(&list, kwezt_today()).iter().map(focus_json).collect();
            Ok(ok(json!({ "focus": v })))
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
            let b = balance(&self.events(&ledger)?);
            let level = rewards::level_for(b.xp);
            Ok(ok(json!({ "favor": b.favor, "debt": b.debt, "xp": b.xp, "done": b.done, "missed": b.missed, "shards": b.shards, "level": level })))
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
        self.events(&ledger)
            .unwrap_or_default()
            .iter()
            .filter_map(|e| match &e.kind {
                kwezt_core::ledger::EventKind::TimeLogged { start_ms, minutes, kind, .. } if kind != "break" && local_day_of(*start_ms) == today => Some(*minutes),
                _ => None,
            })
            .sum()
    }

    /// What the Android side needs while the app is closed: the next `days` days of the
    /// calendar (for the agenda widget) and the reminders in the next 14 days (for alarms).
    /// `{"ok":true,"generated_ms":..,"today":"..","days":[{"day":"..","entries":[..]}],
    ///   "reminders":[{"key":"..","fire_ms":..,"title":"..","body":".."}]}`
    #[func]
    fn schedule(&self, days: i64) -> GString {
        let run = || -> Result<GString, String> {
            let (_, list) = self.load()?;
            Ok(ok(schedule_value(&list, days)))
        };
        run().unwrap_or_else(err)
    }

    /// Milliseconds since 1970 (for timers started in GDScript).
    #[func]
    fn now_ms(&self) -> i64 {
        now_ms()
    }
}

/// Agenda, reminders, "up next" and month counts for the Android widgets (schedule.json).
/// Also used by the background sync job through JNI.
pub fn schedule_value(list: &[Task], days: i64) -> Value {
    let today = kwezt_today();
    let last = today + Duration::days(days.clamp(1, 31) - 1);
    let agenda = items::agenda(&list, today, last);
    let mut out_days = Vec::new();
    let mut d = today;
    while d <= last {
        let entries: Vec<Value> = agenda
            .iter()
            .filter(|e| e.day == d)
            .map(|e| json!({ "time": e.time.map(|x| x.format("%H:%M").to_string()), "title": e.title, "done": e.done }))
            .collect();
        out_days.push(json!({ "day": d.to_string(), "entries": entries }));
        d += Duration::days(1);
    }
    // Reminders in the next 14 days (Android allows plenty of alarms; cap at 64 anyway).
    let now = Local::now().naive_local();
    let mut reminders = Vec::new();
    for r in items::upcoming_reminders(&list, now, now + Duration::days(14)).into_iter().take(64) {
        let fire_ms = Local.from_local_datetime(&r.fire_at).earliest().map(|t| t.timestamp_millis()).unwrap_or(0);
        let when = if r.minutes_before == 0 { "Due now".to_string() } else { format!("Due {}", r.due.format("%a %H:%M")) };
        // fire_local lets the phone convert with its own time zone (safer than Rust's guess).
        reminders.push(json!({ "key": r.key, "fire_ms": fire_ms, "fire_local": r.fire_at.format("%Y-%m-%d %H:%M").to_string(), "title": r.title, "body": when }));
    }
    // Dated tasks of the next 8 weeks, for "Put my tasks in the phone calendar".
    let calendar: Vec<Value> = kwezt_core::views::calendar_items(list, today - Duration::days(7), today + Duration::days(56))
        .into_iter()
        .map(|c| json!({ "key": c.key, "title": c.title, "day": c.day.to_string(), "time": c.time.map(|t| t.format("%H:%M").to_string()), "minutes": c.minutes, "done": c.done }))
        .collect();
    // Habits for the habits widget: today's state and streak, in time order.
    let mut habit_list: Vec<&Task> = list.iter().filter(|t| t.habit && !t.deleted && !t.is_finished()).collect();
    habit_list.sort_by(|a, b| a.due_time.is_none().cmp(&b.due_time.is_none()).then(a.due_time.cmp(&b.due_time)).then(a.title.cmp(&b.title)));
    let habits: Vec<Value> = habit_list
        .iter()
        .map(|t| {
            let due = t.occurrences(today, today);
            let (streak, best) = t.streak(today);
            json!({
                "id": t.id, "title": t.title, "time": t.due_time.map(|x| x.format("%H:%M").to_string()),
                "due_today": !due.is_empty(), "done_today": due.iter().any(|(k, _)| t.done.contains_key(k)),
                "streak": streak, "best": best,
                "per_day": t.needed(), "reps_today": due.iter().map(|(k, _)| t.reps_of(k)).max().unwrap_or(0),
            })
        })
        .collect();
    // What to do now, most urgent first (for the "Up next" widget).
    let focus: Vec<Value> = items::focus(&list, today).into_iter().take(20).map(|f| focus_json(&f)).collect();
    // Open tasks per day of this month (for the month widget).
    let first = today.with_day(1).unwrap_or(today);
    let month_end = kwezt_core::habits::add_months(first, 1) - Duration::days(1);
    let mut counts = Map::new();
    for e in items::agenda(&list, first, month_end).iter().filter(|e| !e.done) {
        let k = e.day.to_string();
        let n = counts.get(&k).and_then(Value::as_i64).unwrap_or(0) + 1;
        counts.insert(k, n.into());
    }
    json!({
        "generated_ms": now_ms(), "today": today.to_string(), "days": out_days, "reminders": reminders, "calendar_items": calendar, "habits": habits,
        "focus": focus, "month": { "first": first.to_string(), "last": month_end.to_string(), "open": counts },
    })
}

fn focus_json(f: &items::FocusEntry) -> Value {
    json!({
        "id": f.task_id,
        "title": f.title,
        "urgency": serde_json::to_value(f.urgency).unwrap_or(Value::Null),
        "day": f.day.map(|d| d.to_string()),
        "time": f.time.map(|t| t.format("%H:%M").to_string()),
        "priority": f.priority,
        "repeating": f.repeating,
    })
}

fn uuid_v4() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[cfg(target_os = "android")]
mod android_jni;
