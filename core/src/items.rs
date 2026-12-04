//! Built-in tasks: the to-do list Kwezt owns (fully editable, unlike external apps).
//!
//! Tasks live in the same append-only ledger as the economy, so folder sync (and later
//! network sync) carries them with no extra machinery:
//!
//! - `ItemSet { item, fields }` creates or edits a task. Each field is last-writer-wins by
//!   event time, so two devices editing different fields both keep their change.
//! - Finishing is the economy's own `TaskDone` with source `kw:<item>` and id
//!   `kw:done:<item>:<occurrence>`, so one event both pays Favor and ticks the task.
//! - A due day that passes unfinished becomes `TaskMissed` (id `kw:missed:<item>:<day>`);
//!   finishing it late pays half and clears that Debt, like recurring tasks in the habit rules.
//!
//! Times here are local wall-clock times (`NaiveDateTime`); the caller converts.

use crate::capture::{self, Captured};
use crate::grading::{grade, Item, Kind, Outcome, Tables};
use crate::habits::{self, Every, Mode, Recurrence, Unit};
use crate::ledger::{Event, EventKind};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Weekday};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};

/// Reminders for tasks without a time are measured from this time on the due day.
pub const DEFAULT_REMIND_AT: (u32, u32) = (9, 0);
/// Kwezt days start at this hour (local time): 01:00 still belongs to the day before.
pub const DAY_STARTS_HOUR: u32 = 4;
/// A late finish pays this share of the on-time Favor.
pub const LATE_FACTOR: f64 = 0.5;
pub const SOURCE_PREFIX: &str = "kw:";

/// How a task repeats. Stored as a field of the task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repeat {
    pub n: i64,
    pub unit: Unit,
    /// Weekdays (`mon`..`sun`) for weekly repeats; empty = same weekday as the first due day.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on: Vec<String>,
    /// Next one opens n units after the day you finished the last one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub after_done: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub notes: String,
    pub tags: Vec<String>,
    pub estimate_minutes: Option<u32>,
    pub priority: Option<u8>,
    pub project: Option<String>,
    pub due_day: Option<NaiveDate>,
    pub due_time: Option<NaiveTime>,
    /// Minutes before the due time.
    pub reminders: Vec<u32>,
    pub repeat: Option<Repeat>,
    pub grade_override: Option<String>,
    /// A habit: a repeating task shown under Habits with its streak.
    pub habit: bool,
    pub deleted: bool,
    pub created_ms: i64,
    /// Finished occurrences: occurrence key (`once` or the open day) -> finish time.
    pub done: BTreeMap<String, i64>,
    /// Occurrence keys charged as missed (with the Debt charged).
    pub missed: BTreeMap<String, i64>,
    /// Times per day (habits like "drink water 8×"). 1 = a plain tick. An occurrence counts
    /// as done once it has this many reps.
    pub per_day: u32,
    /// Reps recorded so far per occurrence key (also for finished ones).
    pub reps: BTreeMap<String, u32>,
}

impl Task {
    /// Times per day, at least 1.
    pub fn needed(&self) -> u32 {
        self.per_day.max(1)
    }

    /// Reps recorded for an occurrence.
    pub fn reps_of(&self, key: &str) -> u32 {
        self.reps.get(key).copied().unwrap_or(0)
    }

    pub fn short_id(&self) -> &str {
        &self.id[..self.id.len().min(6)]
    }

    pub fn to_item(&self) -> Item {
        Item {
            kind: Kind::Task,
            title: self.title.clone(),
            tags: self.tags.clone(),
            estimate_minutes: self.estimate_minutes,
            priority: self.priority,
            r#override: self.grade_override.clone(),
        }
    }

    /// A one-off task is finished once; a repeating one never is (it has occurrences).
    pub fn is_finished(&self) -> bool {
        self.repeat.is_none() && self.done.contains_key("once")
    }

    fn recurrence(&self) -> Option<Recurrence> {
        let r = self.repeat.as_ref()?;
        let start = self.due_day?;
        Some(Recurrence {
            mode: if r.after_done { Mode::AfterDone } else { Mode::Fixed },
            every: Every { n: r.n.max(1), unit: r.unit },
            on: (!r.on.is_empty()).then(|| r.on.clone()),
            start: start.format("%Y-%m-%d").to_string(),
            due_after_days: None,
            ends: None,
        })
    }

    fn done_days(&self) -> Vec<NaiveDate> {
        let mut days: Vec<NaiveDate> = self
            .done
            .values()
            .filter_map(|ms| chrono::TimeZone::timestamp_millis_opt(&chrono::Local, *ms).single())
            .map(|t| (t.naive_local() - Duration::hours(4)).date())
            .collect();
        days.sort();
        days
    }

    /// The occurrences whose day falls in `from..=to`: (occurrence key, day).
    pub fn occurrences(&self, from: NaiveDate, to: NaiveDate) -> Vec<(String, NaiveDate)> {
        let Some(day) = self.due_day else { return Vec::new() };
        let Some(rec) = self.recurrence() else {
            return if from <= day && day <= to { vec![("once".into(), day)] } else { Vec::new() };
        };
        if rec.mode == Mode::AfterDone {
            // Each finish opens the next one; keys are the open days.
            return habits::occurrences(&rec, from, to, &self.done_days())
                .unwrap_or_default()
                .into_iter()
                .map(|o| (o.open.format("%Y-%m-%d").to_string(), o.open))
                .collect();
        }
        habits::occurrences(&rec, from, to, &[])
            .unwrap_or_default()
            .into_iter()
            .map(|o| (o.open.format("%Y-%m-%d").to_string(), o.open))
            .collect()
    }

    /// The occurrence that is current on `today`: the earliest unfinished one up to today,
    /// or else the next one. `None` for a finished one-off task or a task with no due day.
    pub fn current(&self, today: NaiveDate) -> Option<(String, NaiveDate)> {
        let Some(day) = self.due_day else {
            return (!self.done.contains_key("once")).then(|| ("once".to_string(), today));
        };
        if self.repeat.is_none() {
            return (!self.done.contains_key("once")).then(|| ("once".to_string(), day));
        }
        let from = day.min(today - Duration::days(400));
        let past = self.occurrences(from, today);
        if let Some(o) = past.into_iter().find(|(k, _)| !self.done.contains_key(k) && !self.missed.contains_key(k)) {
            return Some(o);
        }
        self.occurrences(today + Duration::days(1), today + Duration::days(800)).into_iter().next()
    }

    /// Habit streak: (current, best). Counts finished occurrences in a row up to today; an
    /// unfinished occurrence before today breaks it, today's open one does not (yet).
    pub fn streak(&self, today: NaiveDate) -> (u32, u32) {
        let Some(start) = self.due_day else { return (0, 0) };
        if self.repeat.is_none() {
            return (0, 0);
        }
        let (mut cur, mut best) = (0u32, 0u32);
        for (key, day) in self.occurrences(start.max(today - Duration::days(800)), today) {
            if self.done.contains_key(&key) {
                cur += 1;
                best = best.max(cur);
            } else if day < today {
                cur = 0;
            }
        }
        (cur, best)
    }

    /// When the task (occurrence on `day`) is due as a wall-clock time.
    pub fn due_at(&self, day: NaiveDate) -> NaiveDateTime {
        let (h, m) = DEFAULT_REMIND_AT;
        let time = self.due_time.unwrap_or_else(|| NaiveTime::from_hms_opt(h, m, 0).unwrap());
        // Kwezt days start at 04:00: 00:30 on the Kwezt day "Wed" is the night after Wednesday,
        // so on the calendar it is Thursday 00:30. (Without this, a reminder set after midnight
        // for "today 00:40" pointed a day back and never fired.)
        if time < NaiveTime::from_hms_opt(DAY_STARTS_HOUR, 0, 0).unwrap() {
            (day + Duration::days(1)).and_time(time)
        } else {
            day.and_time(time)
        }
    }
}

/// Applies one field edit. Unknown fields are ignored (newer builds may add some).
fn apply(t: &mut Task, key: &str, v: &Value) {
    let s = || v.as_str().map(str::to_string);
    match key {
        "title" => t.title = s().unwrap_or_default(),
        "notes" => t.notes = s().unwrap_or_default(),
        "tags" => t.tags = serde_json::from_value(v.clone()).unwrap_or_default(),
        "estimate_minutes" => t.estimate_minutes = v.as_u64().map(|x| x as u32),
        "priority" => t.priority = v.as_u64().map(|x| x as u8),
        "project" => t.project = s(),
        "due_day" => t.due_day = v.as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()),
        "due_time" => t.due_time = v.as_str().and_then(|d| NaiveTime::parse_from_str(d, "%H:%M").ok()),
        "reminders" => t.reminders = serde_json::from_value(v.clone()).unwrap_or_default(),
        "repeat" => t.repeat = serde_json::from_value(v.clone()).ok(),
        "grade_override" => t.grade_override = s(),
        "deleted" => t.deleted = v.as_bool().unwrap_or(false),
        "habit" => t.habit = v.as_bool().unwrap_or(false),
        "per_day" => t.per_day = v.as_u64().map(|x| x.clamp(1, 99) as u32).unwrap_or(1),
        _ => {}
    }
}

/// Folds the ledger into the current task list (deleted tasks included, flagged).
pub fn tasks(events: &[Event]) -> Vec<Task> {
    let mut sorted: Vec<&Event> = events.iter().collect();
    sorted.sort_by(|a, b| a.at_ms.cmp(&b.at_ms).then_with(|| a.id.cmp(&b.id)));
    let mut by_id: BTreeMap<String, Task> = BTreeMap::new();
    for e in sorted {
        match &e.kind {
            EventKind::ItemSet { item, fields } => {
                // Synced settings (views, theme) share the event type but are not tasks.
                if item.starts_with(crate::views::SETTING_PREFIX) || item.starts_with(crate::bad::PREFIX) {
                    continue; // bad habits live in `bad`
                }
                let t = by_id.entry(item.clone()).or_insert_with(|| Task { id: item.clone(), created_ms: e.at_ms, ..Default::default() });
                for (k, v) in fields {
                    apply(t, k, v);
                }
            }
            EventKind::TaskDone { source: Some(src), .. } | EventKind::TaskMissed { source: Some(src), .. } => {
                let Some(item) = src.strip_prefix(SOURCE_PREFIX) else { continue };
                let Some(t) = by_id.get_mut(item) else { continue };
                let last = e.id.rsplit(':').next().unwrap_or("once");
                // Extra reps of a many-times-a-day habit carry "#<n>" after the key.
                let key = last.split('#').next().unwrap_or("once").to_string();
                match &e.kind {
                    EventKind::TaskDone { .. } => {
                        *t.reps.entry(key.clone()).or_insert(0) += 1;
                        t.done.insert(key, e.at_ms);
                    }
                    EventKind::TaskMissed { debt, .. } => {
                        t.missed.insert(key, *debt);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    // An occurrence is done once it has all its reps (per_day may have changed after them).
    for t in by_id.values_mut() {
        let need = t.needed();
        if need > 1 {
            let reps = &t.reps;
            t.done.retain(|k, _| reps.get(k).copied().unwrap_or(0) >= need);
        }
    }
    by_id.into_values().filter(|t| !t.title.is_empty()).collect()
}

// ------------------------------------------------------------------ quick-capture to fields

fn weekday(s: &str) -> Option<Weekday> {
    Some(match s.get(..3)? {
        "mon" => Weekday::Mon,
        "tue" => Weekday::Tue,
        "wed" => Weekday::Wed,
        "thu" => Weekday::Thu,
        "fri" => Weekday::Fri,
        "sat" => Weekday::Sat,
        "sun" => Weekday::Sun,
        _ => return None,
    })
}

/// `today`, `tomorrow`, `fri` (today if it is Friday), `2026-12-24`, `12-24`, `+3d`, `+2w`.
pub fn resolve_day(word: &str, today: NaiveDate) -> Option<NaiveDate> {
    let w = word.to_lowercase();
    match w.as_str() {
        "today" | "tod" => return Some(today),
        "tomorrow" | "tom" | "tmr" => return Some(today + Duration::days(1)),
        _ => {}
    }
    if let Ok(d) = NaiveDate::parse_from_str(&w, "%Y-%m-%d") {
        return Some(d);
    }
    if let Ok(d) = NaiveDate::parse_from_str(&format!("{}-{w}", today.year()), "%Y-%m-%d") {
        return Some(if d < today { NaiveDate::from_ymd_opt(d.year() + 1, d.month(), d.day()).unwrap_or(d) } else { d });
    }
    // Day first, as written in most of Europe: 24.12, 24.12.2026, 24/12.
    for sep in ['.', '/'] {
        let parts: Vec<&str> = w.trim_end_matches(sep).split(sep).collect();
        if (parts.len() == 2 || parts.len() == 3) && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())) {
            let (d, m) = (parts[0].parse::<u32>().ok()?, parts[1].parse::<u32>().ok()?);
            if parts.len() == 3 {
                let y: i32 = parts[2].parse().ok()?;
                let y = if y < 100 { 2000 + y } else { y };
                return NaiveDate::from_ymd_opt(y, m, d);
            }
            let this = NaiveDate::from_ymd_opt(today.year(), m, d)?;
            return Some(if this < today { NaiveDate::from_ymd_opt(today.year() + 1, m, d).unwrap_or(this) } else { this });
        }
    }
    if let Some(rest) = w.strip_prefix('+') {
        let (num, unit) = rest.split_at(rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len()));
        let n: i64 = num.parse().ok()?;
        return Some(match unit {
            "" | "d" => today + Duration::days(n),
            "w" => today + Duration::weeks(n),
            "m" => habits::add_months(today, n),
            _ => return None,
        });
    }
    if w.len() >= 3 && "monday tuesday wednesday thursday friday saturday sunday".split(' ').any(|full| full.starts_with(&w)) {
        let wd = weekday(&w)?;
        let ahead = (wd.num_days_from_monday() as i64 - today.weekday().num_days_from_monday() as i64).rem_euclid(7);
        return Some(today + Duration::days(ahead));
    }
    None
}

/// `daily`, `weekly`, `monthly`, `yearly`, `2d`, `3w`, `mon,thu`, `weekdays`, `after-1w`.
pub fn parse_repeat(s: &str) -> Option<Repeat> {
    let (after_done, s) = match s.strip_prefix("after-") {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let simple = |n, unit| Some(Repeat { n, unit, on: Vec::new(), after_done });
    match s {
        "daily" | "day" => return simple(1, Unit::Day),
        "weekly" | "week" => return simple(1, Unit::Week),
        "monthly" | "month" => return simple(1, Unit::Month),
        "yearly" | "year" => return simple(1, Unit::Year),
        "weekdays" if !after_done => {
            return Some(Repeat { n: 1, unit: Unit::Week, on: ["mon", "tue", "wed", "thu", "fri"].map(String::from).to_vec(), after_done })
        }
        _ => {}
    }
    let split = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    if split > 0 {
        let n: i64 = s[..split].parse().ok().filter(|n| *n > 0)?;
        let unit = match &s[split..] {
            "d" => Unit::Day,
            "w" => Unit::Week,
            "m" => Unit::Month,
            "y" => Unit::Year,
            _ => return None,
        };
        return simple(n, unit);
    }
    if after_done {
        return None;
    }
    let days: Vec<String> = s.split(',').map(|d| weekday(d).map(|w| ["mon", "tue", "wed", "thu", "fri", "sat", "sun"][w.num_days_from_monday() as usize].to_string())).collect::<Option<_>>()?;
    Some(Repeat { n: 1, unit: Unit::Week, on: days, after_done: false })
}

/// Turns a quick-capture line into task fields. Only fields that were typed are set, so the
/// same function serves "add" (all fields) and "edit" (just the changes).
/// Returns the fields and any parts that could not be understood (for a friendly warning).
pub fn fields_from(c: &Captured, today: NaiveDate) -> (Map<String, Value>, Vec<String>) {
    let mut f = Map::new();
    let mut unclear = Vec::new();
    if !c.title.is_empty() {
        f.insert("title".into(), c.title.clone().into());
    }
    if !c.tags.is_empty() {
        f.insert("tags".into(), c.tags.clone().into());
    }
    if let Some(e) = c.estimate_minutes {
        f.insert("estimate_minutes".into(), e.into());
    }
    if let Some(p) = c.priority {
        f.insert("priority".into(), p.into());
    }
    if let Some(p) = &c.project {
        f.insert("project".into(), p.clone().into());
    }
    let mut day = None;
    if let Some(d) = &c.due {
        match resolve_day(d, today) {
            Some(x) => day = Some(x),
            None => unclear.push(format!("@{d}")),
        }
    }
    if let Some(t) = &c.due_time {
        let time = NaiveTime::parse_from_str(t, "%H:%M").ok();
        f.insert("due_time".into(), time.map(|t| t.format("%H:%M").to_string()).into());
        if day.is_none() && c.due.is_none() {
            day = Some(today); // `@18:00` alone means today
        }
    }
    if let Some(r) = &c.repeat {
        match parse_repeat(r) {
            Some(rep) => {
                // A weekly repeat on chosen weekdays starts on the first of those days.
                if day.is_none() {
                    day = Some(today);
                }
                f.insert("repeat".into(), serde_json::to_value(rep).unwrap());
            }
            None => unclear.push(format!("*{r}")),
        }
    }
    if let Some(d) = day {
        f.insert("due_day".into(), d.format("%Y-%m-%d").to_string().into());
    }
    if !c.reminders.is_empty() {
        let mut mins: Vec<u32> = c.reminders.iter().filter_map(|r| capture::parse_offset(r)).collect();
        mins.sort();
        mins.dedup();
        f.insert("reminders".into(), mins.into());
    }
    (f, unclear)
}

pub fn new_task_event(device: &str, fields: Map<String, Value>) -> Event {
    let item = uuid::Uuid::new_v4().simple().to_string();
    Event::new(device, EventKind::ItemSet { item, fields })
}

pub fn edit_event(device: &str, item: &str, fields: Map<String, Value>) -> Event {
    Event::new(device, EventKind::ItemSet { item: item.to_string(), fields })
}

/// Finds a task by id prefix (at least 3 characters) or by title (exact, then unique prefix,
/// case ignored). Deleted and finished one-off tasks are skipped.
pub fn find<'a>(list: &'a [Task], needle: &str) -> Result<&'a Task, String> {
    let n = needle.trim().to_lowercase();
    let live: Vec<&Task> = list.iter().filter(|t| !t.deleted && !t.is_finished()).collect();
    if n.len() >= 3 && n.chars().all(|c| c.is_ascii_hexdigit()) {
        let hits: Vec<&&Task> = live.iter().filter(|t| t.id.starts_with(&n)).collect();
        if hits.len() == 1 {
            return Ok(hits[0]);
        }
    }
    if let Some(t) = live.iter().find(|t| t.title.to_lowercase() == n) {
        return Ok(t);
    }
    let mut hits: Vec<&&Task> = live.iter().filter(|t| t.title.to_lowercase().starts_with(&n)).collect();
    if hits.is_empty() {
        hits = live.iter().filter(|t| t.title.to_lowercase().contains(&n)).collect();
    }
    match hits.len() {
        1 => Ok(hits[0]),
        0 => Err(format!("no open task matches \"{needle}\"")),
        _ => Err(format!(
            "\"{needle}\" matches {} tasks: {}. Use the id instead",
            hits.len(),
            hits.iter().map(|t| format!("{} ({})", t.title, t.short_id())).collect::<Vec<_>>().join(", ")
        )),
    }
}

// ------------------------------------------------------------------ finishing and misses

/// The event for finishing the current occurrence of `task` at `now_ms` (local day `today`).
/// Pays half (and clears that Debt) when the occurrence was already charged as missed.
pub fn finish(task: &Task, device: &str, now_ms: i64, today: NaiveDate, tables: &Tables) -> Result<Vec<Event>, String> {
    let g = grade(&task.to_item(), Outcome::Done, tables).map_err(|e| e.to_string())?;
    // A missed occurrence (still unpaid) is finished first; otherwise the current one.
    let late = task.missed.iter().find(|(k, _)| !task.done.contains_key(*k)).map(|(k, d)| (k.clone(), *d));
    let key = match &late {
        Some((k, _)) => k.clone(),
        None => task.current(today).map(|(k, _)| k).ok_or("this task is already finished")?,
    };
    let source = Some(format!("{SOURCE_PREFIX}{}", task.id));
    // Each rep of a many-times-a-day habit pays in full; reps after the first get "#<time>".
    let rep = task.reps_of(&key) + 1;
    let suffix = if rep > 1 { format!("#{now_ms}") } else { String::new() };
    let favor = if late.is_some() { (g.favor as f64 * LATE_FACTOR + 0.5 + 1e-9).floor() as i64 } else { (g.favor as f64 * streak_bonus(task, today)).round() as i64 };
    let mut out = vec![Event::with_id(
        format!("kw:done:{}:{key}{suffix}", task.id),
        device,
        now_ms,
        EventKind::TaskDone { title: task.title.clone(), grade: g.grade, favor, source, buffs: vec![] },
    )];
    if let Some((k, debt)) = late.filter(|(_, d)| *d > 0) {
        // The miss charged Debt for each missing rep; each late rep clears its share.
        let missing_at_miss = task.needed().saturating_sub(task.reps_of(&k)).max(1) as i64;
        let amount = if task.needed() > 1 { (debt / missing_at_miss.max(1)).max(1).min(debt) } else { debt };
        out.push(Event::with_id(
            format!("kw:cleared:{}:{k}{suffix}", task.id),
            device,
            now_ms,
            EventKind::DebtCleared { amount, reason: format!("finished late: {}", task.title) },
        ));
    }
    Ok(out)
}

/// The habit streak multiplier for finishing today (approved rule: +2 % per streak day after
/// day 7, up to +50 % at day 32). 1.0 for tasks that are not habits.
pub fn streak_bonus(task: &Task, today: NaiveDate) -> f64 {
    if !task.habit {
        return 1.0;
    }
    let done_today = task.occurrences(today, today).iter().any(|(k, _)| task.done.contains_key(k));
    let streak = task.streak(today).0 as i64 + if done_today { 0 } else { 1 };
    let t = crate::habits::HabitTables::default();
    crate::habits::streak_mult(streak, &crate::habits::StreakSettings::default(), &t)
}

/// Misses to record: occurrences whose day is before `today`, unfinished, not yet charged,
/// and not before the task was created. Untagged tasks record the miss with 0 Debt.
pub fn settle(list: &[Task], existing: &[Event], device: &str, today: NaiveDate, now_ms: i64, created_day: impl Fn(i64) -> NaiveDate, tables: &Tables) -> Vec<Event> {
    let known: HashSet<&str> = existing.iter().map(|e| e.id.as_str()).collect();
    let mut out = Vec::new();
    for t in list.iter().filter(|t| !t.deleted && t.due_day.is_some()) {
        let first = created_day(t.created_ms).max(t.due_day.unwrap());
        // Only look back 60 days, so a long absence does not produce a flood of misses.
        let from = first.max(today - Duration::days(60));
        let yesterday = today - Duration::days(1);
        if from > yesterday {
            continue;
        }
        let Ok(g) = grade(&t.to_item(), Outcome::Missed, tables) else { continue };
        for (key, _day) in t.occurrences(from, yesterday) {
            let id = format!("kw:missed:{}:{key}", t.id);
            if t.done.contains_key(&key) || t.missed.contains_key(&key) || known.contains(id.as_str()) {
                continue;
            }
            // Many-times-a-day habits: Debt for each rep that is missing.
            let missing = t.needed().saturating_sub(t.reps_of(&key)).max(1) as i64;
            out.push(Event::with_id(
                id,
                device,
                now_ms,
                EventKind::TaskMissed { title: t.title.clone(), grade: g.grade.clone(), debt: g.debt * missing, source: Some(format!("{SOURCE_PREFIX}{}", t.id)) },
            ));
        }
    }
    out
}

// ------------------------------------------------------------------ agenda and reminders

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AgendaEntry {
    pub day: NaiveDate,
    pub time: Option<NaiveTime>,
    pub task_id: String,
    pub title: String,
    pub done: bool,
    pub missed: bool,
    pub repeating: bool,
}

/// Every occurrence in `from..=to`, sorted by day, then time (untimed last), then title.
pub fn agenda(list: &[Task], from: NaiveDate, to: NaiveDate) -> Vec<AgendaEntry> {
    let mut out = Vec::new();
    for t in list.iter().filter(|t| !t.deleted) {
        for (key, day) in t.occurrences(from, to) {
            out.push(AgendaEntry {
                day,
                time: t.due_time,
                task_id: t.id.clone(),
                title: t.title.clone(),
                done: t.done.contains_key(&key),
                missed: t.missed.contains_key(&key) && !t.done.contains_key(&key),
                repeating: t.repeat.is_some(),
            });
        }
    }
    out.sort_by(|a, b| {
        a.day
            .cmp(&b.day)
            .then_with(|| a.time.is_none().cmp(&b.time.is_none()))
            .then_with(|| a.time.cmp(&b.time))
            .then_with(|| a.title.cmp(&b.title))
    });
    out
}

/// Why a task is near the top of "what to do now".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Urgency {
    /// Missed and not yet finished (finishing gives the Debt back).
    Overdue,
    /// Due today.
    Today,
    /// Priority 1 or 2 with no date, or due tomorrow.
    Important,
    /// Due within the next week.
    Soon,
    /// Everything else (later, or no date and no priority).
    Later,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FocusEntry {
    pub task_id: String,
    pub title: String,
    pub urgency: Urgency,
    pub day: Option<NaiveDate>,
    pub time: Option<NaiveTime>,
    pub priority: Option<u8>,
    pub repeating: bool,
}

/// Open tasks in the order to do them: overdue, due today (by time, then priority), important,
/// soon, later. Within a group, higher priority first, then earlier day and time, then title.
pub fn focus(list: &[Task], today: NaiveDate) -> Vec<FocusEntry> {
    let mut out: Vec<FocusEntry> = list
        .iter()
        .filter(|t| !t.deleted && !t.is_finished())
        .filter_map(|t| {
            let overdue = t.missed.keys().any(|k| !t.done.contains_key(k));
            let next = t.current(today);
            let day = if t.due_day.is_some() { next.as_ref().map(|(_, d)| *d) } else { None };
            if !overdue && next.is_none() {
                return None;
            }
            let urgent_prio = t.priority.is_some_and(|p| p <= 2);
            let urgency = match day {
                _ if overdue => Urgency::Overdue,
                Some(d) if d <= today => Urgency::Today,
                Some(d) if d == today + Duration::days(1) => Urgency::Important,
                None if urgent_prio => Urgency::Important,
                Some(d) if d <= today + Duration::days(7) => Urgency::Soon,
                _ => Urgency::Later,
            };
            Some(FocusEntry { task_id: t.id.clone(), title: t.title.clone(), urgency, day, time: t.due_time, priority: t.priority, repeating: t.repeat.is_some() })
        })
        .collect();
    out.sort_by(|a, b| {
        a.urgency
            .cmp(&b.urgency)
            .then_with(|| a.priority.unwrap_or(9).cmp(&b.priority.unwrap_or(9)))
            .then_with(|| a.day.is_none().cmp(&b.day.is_none()).then_with(|| a.day.cmp(&b.day)))
            .then_with(|| a.time.is_none().cmp(&b.time.is_none()).then_with(|| a.time.cmp(&b.time)))
            .then_with(|| a.title.cmp(&b.title))
    });
    out
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reminder {
    /// Stable key, so each reminder fires once per device.
    pub key: String,
    pub task_id: String,
    pub title: String,
    pub due: NaiveDateTime,
    pub fire_at: NaiveDateTime,
    pub minutes_before: u32,
}

/// Reminders that should fire in `(now - lookback, now]` and are not in `sent`.
/// A reminder missed because the computer was off fires once when it is back within `lookback`.
pub fn due_reminders(list: &[Task], now: NaiveDateTime, lookback: Duration, sent: &HashSet<String>) -> Vec<Reminder> {
    let mut out = Vec::new();
    let today = now.date();
    for t in list.iter().filter(|t| !t.deleted && !t.reminders.is_empty() && !t.is_finished()) {
        let max_before = *t.reminders.iter().max().unwrap_or(&0) as i64;
        let to = today + Duration::days(max_before / 1440 + 2);
        for (key, day) in t.occurrences(today - Duration::days(2), to) {
            if t.done.contains_key(&key) {
                continue;
            }
            let due = t.due_at(day);
            for m in &t.reminders {
                let fire_at = due - Duration::minutes(*m as i64);
                let rkey = format!("{}:{key}:{m}", t.id);
                if fire_at <= now && fire_at > now - lookback && !sent.contains(&rkey) {
                    out.push(Reminder { key: rkey, task_id: t.id.clone(), title: t.title.clone(), due, fire_at, minutes_before: *m });
                }
            }
        }
    }
    out.sort_by_key(|r| r.fire_at);
    out
}

/// Every reminder that fires in `(from, to]`, in time order (for scheduling phone alarms).
pub fn upcoming_reminders(list: &[Task], from: NaiveDateTime, to: NaiveDateTime) -> Vec<Reminder> {
    let mut out = Vec::new();
    for t in list.iter().filter(|t| !t.deleted && !t.reminders.is_empty() && !t.is_finished()) {
        let max_before = *t.reminders.iter().max().unwrap_or(&0) as i64;
        for (key, day) in t.occurrences(from.date() - Duration::days(1), to.date() + Duration::days(max_before / 1440 + 1)) {
            if t.done.contains_key(&key) {
                continue;
            }
            let due = t.due_at(day);
            for m in &t.reminders {
                let fire_at = due - Duration::minutes(*m as i64);
                if fire_at > from && fire_at <= to {
                    out.push(Reminder { key: format!("{}:{key}:{m}", t.id), task_id: t.id.clone(), title: t.title.clone(), due, fire_at, minutes_before: *m });
                }
            }
        }
    }
    out.sort_by(|a, b| a.fire_at.cmp(&b.fire_at).then_with(|| a.key.cmp(&b.key)));
    out
}

/// The next reminder after `now` (for "next reminder at ..." messages and timers).
pub fn next_reminder(list: &[Task], now: NaiveDateTime) -> Option<Reminder> {
    let far = Duration::days(40);
    let mut best: Option<Reminder> = None;
    for t in list.iter().filter(|t| !t.deleted && !t.reminders.is_empty() && !t.is_finished()) {
        for (key, day) in t.occurrences(now.date() - Duration::days(1), now.date() + far) {
            if t.done.contains_key(&key) {
                continue;
            }
            let due = t.due_at(day);
            for m in &t.reminders {
                let fire_at = due - Duration::minutes(*m as i64);
                if fire_at > now && best.as_ref().map_or(true, |b| fire_at < b.fire_at) {
                    best = Some(Reminder { key: format!("{}:{key}:{m}", t.id), task_id: t.id.clone(), title: t.title.clone(), due, fire_at, minutes_before: *m });
                }
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    // 2026-12-02 is a Wednesday.
    const TODAY: &str = "2026-12-02";

    fn add(events: &mut Vec<Event>, line: &str, at_ms: i64) -> String {
        let (f, unclear) = fields_from(&capture::parse(line), day(TODAY));
        assert!(unclear.is_empty(), "{unclear:?}");
        let mut e = new_task_event("dev", f);
        e.at_ms = at_ms;
        let EventKind::ItemSet { item, .. } = &e.kind else { unreachable!() };
        let id = item.clone();
        events.push(e);
        id
    }

    #[test]
    fn day_words() {
        let t = day(TODAY);
        assert_eq!(resolve_day("today", t), Some(t));
        assert_eq!(resolve_day("tomorrow", t), Some(day("2026-12-03")));
        assert_eq!(resolve_day("fri", t), Some(day("2026-12-04")));
        assert_eq!(resolve_day("wed", t), Some(t));
        assert_eq!(resolve_day("Monday", t), Some(day("2026-12-07")));
        assert_eq!(resolve_day("12-24", t), Some(day("2026-12-24")));
        assert_eq!(resolve_day("01-05", t), Some(day("2027-01-05")));
        assert_eq!(resolve_day("+2w", t), Some(day("2026-12-16")));
        assert_eq!(resolve_day("2027-03-01", t), Some(day("2027-03-01")));
        assert_eq!(resolve_day("someday", t), None);
    }

    #[test]
    fn repeats() {
        assert_eq!(parse_repeat("weekly").unwrap().unit, Unit::Week);
        assert_eq!(parse_repeat("3d").unwrap().n, 3);
        assert_eq!(parse_repeat("mon,thu").unwrap().on, vec!["mon", "thu"]);
        assert!(parse_repeat("after-2w").unwrap().after_done);
        assert!(parse_repeat("sometimes").is_none());
    }

    #[test]
    fn add_edit_and_last_writer_wins() {
        let mut ev = Vec::new();
        let id = add(&mut ev, "Fix bike #hard ~30m @fri @14:00 ^30m +Home", 1000);
        ev.push(Event { at_ms: 3000, ..edit_event("phone", &id, fields_from(&capture::parse("@sat"), day(TODAY)).0) });
        ev.push(Event { at_ms: 2000, ..edit_event("pc", &id, fields_from(&capture::parse("Repair bike"), day(TODAY)).0) });
        let list = tasks(&ev);
        let t = &list[0];
        assert_eq!(t.title, "Repair bike");
        assert_eq!(t.due_day, Some(day("2026-12-05")));
        assert_eq!(t.due_time, NaiveTime::from_hms_opt(14, 0, 0));
        assert_eq!(t.reminders, vec![30]);
        assert_eq!(t.tags, vec!["hard"]);
        assert_eq!(find(&list, "repair").unwrap().id, id);
        assert_eq!(find(&list, &id[..4]).unwrap().id, id);
        assert_eq!(find(&list, "bike").unwrap().id, id);
    }

    #[test]
    fn finish_pays_and_ticks() {
        let mut ev = Vec::new();
        add(&mut ev, "Fix bike #hard ~30m @fri", 1000);
        let list = tasks(&ev);
        let done = finish(&list[0], "dev", 5000, day(TODAY), &Tables::default()).unwrap();
        assert!(matches!(done[0].kind, EventKind::TaskDone { favor: 38, .. }));
        ev.extend(done);
        let list = tasks(&ev);
        assert!(list[0].is_finished());
        assert!(find(&list, "fix bike").is_err());
        assert_eq!(crate::ledger::balance(&ev).favor, 38);
    }

    #[test]
    fn weekly_repeat_agenda_and_misses() {
        let mut ev = Vec::new();
        add(&mut ev, "Bins out #easy @mon *weekly", 0);
        let list = tasks(&ev);
        let a = agenda(&list, day("2026-12-01"), day("2026-12-31"));
        let days: Vec<String> = a.iter().map(|e| e.day.to_string()).collect();
        assert_eq!(days, ["2026-12-07", "2026-12-14", "2026-12-21", "2026-12-28"]);

        // On the 15th: the 7th and 14th were missed, each once.
        let created = |_ms: i64| day(TODAY);
        let misses = settle(&list, &ev, "dev", day("2026-12-15"), 9, created, &Tables::default());
        assert_eq!(misses.iter().map(|e| e.id.rsplit(':').next().unwrap()).collect::<Vec<_>>(), ["2026-12-07", "2026-12-14"]);
        assert!(matches!(misses[0].kind, EventKind::TaskMissed { debt: 6, .. }));
        ev.extend(misses);
        let list = tasks(&ev);
        assert!(settle(&list, &ev, "dev", day("2026-12-15"), 9, created, &Tables::default()).is_empty());

        // Finishing now settles the oldest missed one late: half Favor, Debt cleared.
        let late = finish(&list[0], "dev", 10, day("2026-12-15"), &Tables::default()).unwrap();
        assert!(matches!(late[0].kind, EventKind::TaskDone { favor: 5, .. }));
        assert!(matches!(late[1].kind, EventKind::DebtCleared { amount: 6, .. }));
    }

    #[test]
    fn untimed_and_unplanned_tasks() {
        let mut ev = Vec::new();
        add(&mut ev, "Someday read a book", 0);
        add(&mut ev, "Call bank @18:30", 0);
        let list = tasks(&ev);
        let a = agenda(&list, day(TODAY), day(TODAY));
        assert_eq!(a.len(), 1, "a task with no day is not on the calendar");
        assert_eq!(a[0].title, "Call bank");
        assert!(settle(&list, &ev, "dev", day("2026-12-09"), 0, |_| day(TODAY), &Tables::default())
            .iter()
            .all(|e| matches!(e.kind, EventKind::TaskMissed { debt: 0, .. })));
    }

    #[test]
    fn reminders_fire_once() {
        let mut ev = Vec::new();
        add(&mut ev, "Dentist @fri @14:00 ^1h ^1d", 0);
        let list = tasks(&ev);
        let mut sent = HashSet::new();
        let look = Duration::hours(12);
        assert!(due_reminders(&list, at("2026-12-03 13:59"), look, &sent).is_empty());
        let r = due_reminders(&list, at("2026-12-03 14:00"), look, &sent);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].minutes_before, 1440);
        sent.insert(r[0].key.clone());
        assert!(due_reminders(&list, at("2026-12-03 14:05"), look, &sent).is_empty());
        let n = next_reminder(&list, at("2026-12-03 14:05")).unwrap();
        assert_eq!(n.fire_at, at("2026-12-04 13:00"));
        // The computer was off at 13:00; it fires when it is back at 13:40.
        assert_eq!(due_reminders(&list, at("2026-12-04 13:40"), look, &sent).len(), 1);
        let up = upcoming_reminders(&list, at("2026-12-02 00:00"), at("2026-12-09 00:00"));
        assert_eq!(up.iter().map(|r| r.fire_at).collect::<Vec<_>>(), [at("2026-12-03 14:00"), at("2026-12-04 13:00")]);
    }

    #[test]
    fn focus_order() {
        let mut ev = Vec::new();
        add(&mut ev, "Someday", 0);
        add(&mut ev, "Urgent thing !1", 0);
        add(&mut ev, "Dentist @fri", 0);
        add(&mut ev, "Call @today @18:00", 0);
        add(&mut ev, "Pay @today !2", 0);
        add(&mut ev, "Tomorrow thing @tomorrow", 0);
        add(&mut ev, "Next month @2027-01-10", 0);
        let f = focus(&tasks(&ev), day(TODAY));
        let titles: Vec<&str> = f.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, ["Pay", "Call", "Urgent thing", "Tomorrow thing", "Dentist", "Next month", "Someday"]);
        assert_eq!(f[0].urgency, Urgency::Today);
    }

    #[test]
    fn habit_streaks() {
        let mut ev = Vec::new();
        let id = add(&mut ev, "Meditate @2026-11-28 *daily", 0);
        for d in ["2026-11-28", "2026-11-29", "2026-11-30", "2026-12-02"] {
            ev.push(Event::with_id(format!("kw:done:{id}:{d}"), "dev", 1, EventKind::TaskDone {
                title: "Meditate".into(), grade: "easy".into(), favor: 10, source: Some(format!("{SOURCE_PREFIX}{id}")), buffs: vec![],
            }));
        }
        let t = &tasks(&ev)[0];
        assert_eq!(t.streak(day(TODAY)), (1, 3));
        // Today still open does not break yesterday's run.
        let t2 = &tasks(&ev[..4])[0]; // done 28, 29, 30; 1 Dec missed
        assert_eq!(t2.streak(day("2026-11-30")), (3, 3));
    }

    #[test]
    fn habit_streak_pays_a_bonus() {
        // Done every day from 22 Nov to 1 Dec: finishing on 2 Dec makes an 11-day streak,
        // which pays 1 + 0.02 x (11 - 7) = 1.08 x the Favor.
        let mut ev = Vec::new();
        let id = add(&mut ev, "Meditate #medium @2026-11-22 *daily", 0);
        let mut e = edit_event("dev", &id, [("habit".to_string(), serde_json::json!(true))].into_iter().collect());
        e.at_ms = 1;
        ev.push(e);
        let mut d = day("2026-11-22");
        while d < day(TODAY) {
            ev.push(Event::with_id(format!("kw:done:{id}:{d}"), "dev", 2, EventKind::TaskDone {
                title: "Meditate".into(), grade: "medium".into(), favor: 20, source: Some(format!("{SOURCE_PREFIX}{id}")), buffs: vec![],
            }));
            d += Duration::days(1);
        }
        let t = &tasks(&ev)[0];
        assert!(t.habit);
        assert!((streak_bonus(t, day(TODAY)) - 1.08).abs() < 1e-9);
        let out = finish(t, "dev", 3, day(TODAY), &Tables::default()).unwrap();
        let EventKind::TaskDone { favor, .. } = &out[0].kind else { panic!() };
        let base = grade(&t.to_item(), Outcome::Done, &Tables::default()).unwrap().favor;
        assert_eq!(*favor, (base as f64 * 1.08).round() as i64);
        // Not a habit: no bonus.
        let mut plain = t.clone();
        plain.habit = false;
        assert_eq!(streak_bonus(&plain, day(TODAY)), 1.0);
    }

    #[test]
    fn habits_done_several_times_a_day() {
        // Drink water 3x a day: each rep pays, the day counts as done after the third.
        let mut ev = Vec::new();
        let id = add(&mut ev, "Drink water #easy @2026-12-02 *daily", 0);
        let mut e = edit_event("dev", &id, [("habit".to_string(), serde_json::json!(true)), ("per_day".to_string(), serde_json::json!(3))].into_iter().collect());
        e.at_ms = 1;
        ev.push(e);
        let tables = Tables::default();
        let mut ids = HashSet::new();
        for n in 0..3 {
            let t = &tasks(&ev)[0];
            assert_eq!(t.needed(), 3);
            assert_eq!(t.reps_of(TODAY), n);
            assert!(!t.done.contains_key(TODAY));
            let out = finish(t, "dev", 100 + n as i64, day(TODAY), &tables).unwrap();
            assert!(ids.insert(out[0].id.clone()), "rep ids must differ");
            let EventKind::TaskDone { favor, .. } = &out[0].kind else { panic!() };
            assert!(*favor > 0);
            ev.extend(out);
        }
        let t = &tasks(&ev)[0];
        assert_eq!(t.reps_of(TODAY), 3);
        assert!(t.done.contains_key(TODAY));
        assert_eq!(t.streak(day(TODAY)).0, 1);
        // A day with 1 of 3 reps is charged Debt for the 2 missing.
        let mut ev2 = Vec::new();
        let id2 = add(&mut ev2, "Stretch #easy @2026-12-01 *daily", 0);
        let mut e = edit_event("dev", &id2, [("per_day".to_string(), serde_json::json!(3))].into_iter().collect());
        e.at_ms = 1;
        ev2.push(e);
        ev2.push(Event::with_id(format!("kw:done:{id2}:2026-12-01"), "dev", 2, EventKind::TaskDone {
            title: "Stretch".into(), grade: "easy".into(), favor: 10, source: Some(format!("{SOURCE_PREFIX}{id2}")), buffs: vec![],
        }));
        let list = tasks(&ev2);
        assert_eq!(list[0].reps_of("2026-12-01"), 1);
        let misses = settle(&list, &ev2, "dev", day(TODAY), 9, |_| day("2026-12-01"), &tables);
        let one = grade(&list[0].to_item(), Outcome::Missed, &tables).unwrap().debt;
        let EventKind::TaskMissed { debt, .. } = &misses[0].kind else { panic!() };
        assert_eq!(*debt, one * 2);
    }

    #[test]
    fn explains_tokens() {
        let toks = explain("Dentist @fri @14:00 ^1h #medium #work !1 ~30m *weekly @blub", day(TODAY));
        let kinds: Vec<(&str, bool)> = toks.iter().map(|t| (t.kind, t.ok)).collect();
        assert_eq!(kinds, [("title", true), ("day", true), ("time", true), ("remind", true), ("grade", true), ("tag", true),
            ("priority", true), ("estimate", true), ("repeat", true), ("day", false)]);
        assert_eq!(toks[1].meaning, "Fri 4 Dec");
        assert_eq!(toks[3].meaning, "remind 1 h before");
        assert_eq!(toks[8].meaning, "every week");
        assert_eq!(explain("x @tomorrow", day(TODAY))[1].meaning, "tomorrow (Thu 3 Dec)");
        assert_eq!(resolve_day("24.12", day(TODAY)), Some(day("2026-12-24")));
        assert_eq!(resolve_day("3.1.", day(TODAY)), Some(day("2027-01-03")));
        assert_eq!(resolve_day("1/2/2027", day(TODAY)), Some(day("2027-02-01")));
        assert_eq!(resolve_day("12-24", day(TODAY)), Some(day("2026-12-24")));
    }

    #[test]
    fn after_midnight_times_belong_to_the_night() {
        // At 00:30 on Thu 3 Dec the Kwezt day is still Wed 2 Dec. "@today @00:40" then means
        // the coming 00:40, ten minutes from now, not 24 hours ago.
        let mut ev = Vec::new();
        add(&mut ev, "Late reminder @today @00:40 ^0", 0);
        let list = tasks(&ev);
        assert_eq!(list[0].due_at(day(TODAY)), at("2026-12-03 00:40"));
        let n = next_reminder(&list, at("2026-12-03 00:30")).unwrap();
        assert_eq!(n.fire_at, at("2026-12-03 00:40"));
        let due = due_reminders(&list, at("2026-12-03 00:41"), Duration::hours(12), &HashSet::new());
        assert_eq!(due.len(), 1);
    }

    #[test]
    fn untimed_reminders_use_nine_am() {
        let mut ev = Vec::new();
        add(&mut ev, "Pay rent @tomorrow ^0", 0);
        let n = next_reminder(&tasks(&ev), at("2026-12-02 20:00")).unwrap();
        assert_eq!(n.fire_at, at("2026-12-03 09:00"));
    }
}


/// Repeat in plain words: "every day", "every 2 weeks", "Mon, Thu", "every week after done".
pub fn describe_repeat(r: &Repeat) -> String {
    let unit = match r.unit {
        Unit::Day => "day",
        Unit::Week => "week",
        Unit::Month => "month",
        Unit::Year => "year",
    };
    let mut s = if !r.on.is_empty() {
        let days: Vec<String> = r.on.iter().map(|d| {
            let mut c = d.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }).collect();
        if r.on.len() == 5 && ["mon", "tue", "wed", "thu", "fri"].iter().all(|d| r.on.iter().any(|x| x == d)) {
            "every weekday".to_string()
        } else {
            format!("every {}", days.join(", "))
        }
    } else if r.n == 1 {
        format!("every {unit}")
    } else {
        format!("every {} {unit}s", r.n)
    };
    if r.after_done {
        s.push_str(" after done");
    }
    s
}

/// One word of a quick-capture line, as the app shows it: what it means, or that it was not
/// understood. `kind` is title, day, time, repeat, remind, grade, tag, priority, estimate,
/// project or unknown.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Token {
    pub text: String,
    pub kind: &'static str,
    pub ok: bool,
    pub meaning: String,
    /// Machine value for the editor: ISO day, HH:MM, repeat word, minutes, grade, priority.
    pub value: String,
}

pub const GRADE_WORDS: [&str; 5] = ["trivial", "easy", "medium", "hard", "epic"];

/// Explains every word of a capture line (used for live colouring while typing).
pub fn explain(line: &str, today: NaiveDate) -> Vec<Token> {
    let mut out = Vec::new();
    for tok in line.split_whitespace() {
        let first = tok.chars().next().unwrap_or(' ');
        let rest: String = tok.chars().skip(1).collect();
        let mk = |kind: &'static str, ok: bool, meaning: String| Token { text: tok.to_string(), kind, ok, meaning, value: String::new() };
        let val = |mut t: Token, v: String| { t.value = v; t };
        let t = match first {
            '@' if capture::is_clock(&rest) => {
                let v = NaiveTime::parse_from_str(&rest, "%H:%M").map(|t| t.format("%H:%M").to_string()).unwrap_or_default();
                val(mk("time", true, format!("at {v}")), v)
            }
            '@' if !rest.is_empty() => match resolve_day(&rest, today) {
                Some(d) => val(mk("day", true, nice_day(d, today)), d.format("%Y-%m-%d").to_string()),
                None => mk("day", false, "day not understood: try @today, @fri, @24.12 or @+3d".into()),
            },
            '*' if rest.len() > 1 => match parse_repeat(&rest.to_lowercase()) {
                Some(r) => val(mk("repeat", true, describe_repeat(&r)), rest.to_lowercase()),
                None => mk("repeat", false, "repeat not understood: try *daily, *weekly or *mon,thu".into()),
            },
            '^' if !rest.is_empty() => match capture::parse_offset(&rest.to_lowercase()) {
                Some(0) => val(mk("remind", true, "remind at the time".into()), "0".into()),
                Some(m) => val(mk("remind", true, format!("remind {} before", nice_minutes(m))), m.to_string()),
                None => mk("remind", false, "reminder not understood: try ^0, ^15m or ^1h".into()),
            },
            '#' if !rest.is_empty() => {
                let w = rest.to_lowercase();
                if GRADE_WORDS.contains(&w.as_str()) {
                    val(mk("grade", true, format!("difficulty {w}")), w.clone())
                } else {
                    mk("tag", true, format!("tag {w}"))
                }
            }
            '!' => match rest.parse::<u8>() {
                Ok(p @ 1..=4) => val(mk("priority", true, ["urgent", "important", "normal", "low"][(p - 1) as usize].to_string()), p.to_string()),
                _ => mk("priority", false, "importance not understood: try !1 (urgent) to !4 (low)".into()),
            },
            '~' => match capture::parse_duration(&rest) {
                Some(m) => val(mk("estimate", true, format!("takes about {}", nice_minutes(m))), m.to_string()),
                None => mk("estimate", false, "time estimate not understood: try ~30m or ~2h".into()),
            },
            '+' if rest.len() > 0 => mk("project", true, format!("project {rest}")),
            _ => mk("title", true, String::new()),
        };
        out.push(t);
    }
    out
}

fn nice_minutes(m: u32) -> String {
    match m {
        m if m >= 1440 && m % 1440 == 0 => { let d = m / 1440; if d == 1 { "1 day".into() } else { format!("{d} days") } }
        m if m >= 60 && m % 60 == 0 => format!("{} h", m / 60),
        m if m >= 60 => format!("{} h {} min", m / 60, m % 60),
        m => format!("{m} min"),
    }
}

fn nice_day(d: NaiveDate, today: NaiveDate) -> String {
    let rel = (d - today).num_days();
    let name = d.format("%a %-d %b").to_string();
    match rel {
        0 => format!("today ({name})"),
        1 => format!("tomorrow ({name})"),
        -1 => format!("yesterday ({name})"),
        _ => name,
    }
}
