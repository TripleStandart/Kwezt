//! Progress at a glance: a heatmap per habit and day-by-day totals (done, Favor, Debt, focus
//! minutes) for the last weeks. Everything is computed from the ledger, nothing is stored.

use crate::items::{Task, DAY_STARTS_HOUR};
use crate::ledger::{Event, EventKind};
use chrono::{Duration, NaiveDate, TimeZone};
use serde::Serialize;
use std::collections::BTreeMap;

/// One habit's days, oldest first, one letter per day:
/// `d` done, `p` partly done (some of several times a day), `m` missed, `o` open today,
/// `-` not due that day (or before the habit started).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HabitDays {
    pub id: String,
    pub title: String,
    pub days: String,
    pub done: u32,
    pub due: u32,
    pub streak: u32,
    pub best: u32,
}

/// Totals for one Kwezt day.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DayTotals {
    pub day: String,
    pub done: u32,
    pub missed: u32,
    pub favor: i64,
    pub debt: i64,
    pub focus_minutes: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Progress {
    pub from: String,
    pub to: String,
    pub habits: Vec<HabitDays>,
    pub days: Vec<DayTotals>,
    /// Sums over the last 7 days (today included).
    pub week: DayTotals,
    /// The best day in the range by things done.
    pub best_day: Option<DayTotals>,
}

/// The Kwezt day an event time (ms) falls on: the day starts at 04:00 local time.
pub fn kwezt_day(ms: i64) -> Option<NaiveDate> {
    let t = chrono::Local.timestamp_millis_opt(ms).single()?.naive_local();
    Some((t - Duration::hours(DAY_STARTS_HOUR as i64)).date())
}

/// One letter per day for `t` over `from..=today`.
pub fn habit_days(t: &Task, from: NaiveDate, today: NaiveDate) -> HabitDays {
    let mut by_day: BTreeMap<NaiveDate, char> = BTreeMap::new();
    let (mut done, mut due) = (0u32, 0u32);
    for (key, day) in t.occurrences(from, today) {
        let c = if t.done.contains_key(&key) {
            'd'
        } else if t.reps_of(&key) > 0 {
            'p'
        } else if day < today {
            'm'
        } else {
            'o'
        };
        if c == 'd' {
            done += 1;
        }
        if c != 'o' || t.done.contains_key(&key) {
            due += 1;
        }
        by_day.insert(day, c);
    }
    let created = kwezt_day(t.created_ms).unwrap_or(from);
    let mut days = String::new();
    let mut d = from;
    while d <= today {
        let c = by_day.get(&d).copied().unwrap_or('-');
        // Days before the habit existed are not misses.
        days.push(if c == 'm' && d < created { '-' } else { c });
        d += Duration::days(1);
    }
    // Due days: everything shown except "not due" and today's open one.
    let _ = due;
    let due = days.chars().filter(|c| *c != '-' && *c != 'o').count() as u32;
    let (streak, best) = t.streak(today);
    HabitDays { id: t.id.clone(), title: t.title.clone(), days, done, due, streak, best }
}

/// Progress over the `days` days up to `today` (inclusive).
pub fn progress(list: &[Task], events: &[Event], today: NaiveDate, days: u32) -> Progress {
    let days = days.clamp(7, 400) as i64;
    let from = today - Duration::days(days - 1);
    let habits = list
        .iter()
        .filter(|t| t.habit && !t.deleted)
        .map(|t| habit_days(t, from, today))
        .collect();
    let mut totals: BTreeMap<NaiveDate, DayTotals> = BTreeMap::new();
    let mut d = from;
    while d <= today {
        totals.insert(d, DayTotals { day: d.to_string(), ..Default::default() });
        d += Duration::days(1);
    }
    for e in events {
        let Some(day) = kwezt_day(e.at_ms) else { continue };
        let Some(row) = totals.get_mut(&day) else { continue };
        match &e.kind {
            EventKind::TaskDone { favor, .. } => {
                row.done += 1;
                row.favor += favor;
            }
            EventKind::TaskMissed { debt, .. } => {
                row.missed += 1;
                row.debt += debt;
            }
            EventKind::DebtAdded { amount, .. } => row.debt += amount,
            EventKind::TimeLogged { minutes, kind, .. } if kind != "break" => row.focus_minutes += minutes,
            _ => {}
        }
    }
    let days: Vec<DayTotals> = totals.into_values().collect();
    let mut week = DayTotals { day: "week".into(), ..Default::default() };
    for r in days.iter().rev().take(7) {
        week.done += r.done;
        week.missed += r.missed;
        week.favor += r.favor;
        week.debt += r.debt;
        week.focus_minutes += r.focus_minutes;
    }
    let best_day = days.iter().filter(|r| r.done > 0).max_by_key(|r| (r.done, r.day.clone())).cloned();
    Progress { from: from.to_string(), to: today.to_string(), habits, days, week, best_day }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{tasks, SOURCE_PREFIX};
    use serde_json::json;

    fn day(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn noon(s: &str) -> i64 {
        chrono::Local.from_local_datetime(&day(s).and_hms_opt(12, 0, 0).unwrap()).single().unwrap().timestamp_millis()
    }

    #[test]
    fn heatmap_and_totals() {
        let mut fields = serde_json::Map::new();
        for (k, v) in [("title", json!("Read")), ("due_day", json!("2026-11-28")), ("repeat", json!({"n": 1, "unit": "day"})), ("habit", json!(true))] {
            fields.insert(k.into(), v);
        }
        let mut ev = vec![Event::with_id("set1".into(), "dev", noon("2026-11-28") - 3_600_000, EventKind::ItemSet { item: "h1".into(), fields })];
        for d in ["2026-11-28", "2026-11-29", "2026-12-01"] {
            ev.push(Event::with_id(format!("kw:done:h1:{d}"), "dev", noon(d), EventKind::TaskDone {
                title: "Read".into(), grade: "easy".into(), favor: 10, source: Some(format!("{SOURCE_PREFIX}h1")), buffs: vec![],
            }));
        }
        let list = tasks(&ev);
        let p = progress(&list, &ev, day("2026-12-02"), 7);
        assert_eq!(p.from, "2026-11-26");
        // 26, 27 before it started; 28, 29 done; 30 missed; 1 done; 2 open.
        assert_eq!(p.habits[0].days, "--ddmdo");
        assert_eq!(p.habits[0].done, 3);
        assert_eq!(p.days.len(), 7);
        assert_eq!(p.week.done, 3);
        assert_eq!(p.week.favor, 30);
        assert_eq!(p.best_day.as_ref().unwrap().done, 1);
    }
}
