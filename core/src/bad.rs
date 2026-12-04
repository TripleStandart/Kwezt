//! Breaking bad habits, built on the approved reduction rules in [`crate::habits`]
//! (baseline, target, one period, weekly review) plus what makes it feel good:
//!
//! - **Two modes.** *Quit*: the target is 0 from day one (an optional estimate of how often you
//!   do it now sets the starting point). *Cut down*: 14 days of logging only, then a target 10 %
//!   below your baseline that the weekly review moves (approved rules).
//! - **Clean periods pay.** Every day (or week) at or under the target pays 10 x W x
//!   (1 + progress) x streak bonus, and drops a chest. Quitting fully (target 0) pays double.
//! - **Urges pay.** "I felt the urge and didn't" pays a quarter of a clean day (at least 2 Favor),
//!   up to 5 times a day per habit, so surfing an urge is a win in the moment.
//! - **Milestones.** 1, 3, 7, 14, 30, 60, 90, 180 and 365 clean days in a row each drop a chest
//!   once per habit (rare, epic from 30, legendary from 90).
//! - **Slips are never crushing.** Logging honestly costs nothing unless you switch Debt on for
//!   that habit (off by default). A slip only ends the current period's reward; the streak keeps
//!   half its days (approved soft reset) and the best streak is kept.
//!
//! Habits are `ItemSet` items with id `bad:<uuid>`; logs are `HabitLogged` events. Everything is
//! derived from the ledger; pay-outs use fixed event ids so devices never pay twice.

use crate::grading::Tables;
use crate::habits::{self, HabitTables, StreakSettings};
use crate::ledger::{Event, EventKind};
use crate::rewards::{day_of, Rng};
use chrono::{Datelike, Duration, NaiveDate};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};

pub const PREFIX: &str = "bad:";
pub const URGE_CAP_PER_DAY: usize = 5;
pub const MILESTONES: [i64; 9] = [1, 3, 7, 14, 30, 60, 90, 180, 365];

#[derive(Debug, Clone, Default)]
pub struct BadHabit {
    pub id: String,
    pub title: String,
    /// `quit` or `reduce`.
    pub mode: String,
    /// `times` or `minutes`.
    pub unit: String,
    /// `day` or `week`.
    pub period: String,
    pub goal: f64,
    /// How often you do it now, per period (optional; skips the 14-day baseline).
    pub estimate: Option<f64>,
    pub punish: bool,
    pub grade: Option<String>,
    pub deleted: bool,
    pub created_ms: i64,
}

impl BadHabit {
    fn days(&self) -> i64 {
        if self.period == "week" {
            7
        } else {
            1
        }
    }
    fn quit(&self) -> bool {
        self.mode != "reduce"
    }
}

/// Every bad habit from the ledger (deleted ones flagged).
pub fn habits(events: &[Event]) -> Vec<BadHabit> {
    let mut by_id: BTreeMap<String, BadHabit> = BTreeMap::new();
    let mut sorted: Vec<&Event> = events.iter().collect();
    sorted.sort_by(|a, b| a.at_ms.cmp(&b.at_ms).then_with(|| a.id.cmp(&b.id)));
    for e in sorted {
        let EventKind::ItemSet { item, fields } = &e.kind else { continue };
        if !item.starts_with(PREFIX) {
            continue;
        }
        let h = by_id.entry(item.clone()).or_insert_with(|| BadHabit {
            id: item.clone(),
            mode: "quit".into(),
            unit: "times".into(),
            period: "day".into(),
            created_ms: e.at_ms,
            ..Default::default()
        });
        for (k, v) in fields {
            let s = || v.as_str().map(str::to_string);
            match k.as_str() {
                "title" => h.title = s().unwrap_or_default(),
                "mode" => h.mode = s().filter(|m| m == "quit" || m == "reduce").unwrap_or_else(|| "quit".into()),
                "unit" => h.unit = s().filter(|m| m == "times" || m == "minutes").unwrap_or_else(|| "times".into()),
                "period" => h.period = s().filter(|m| m == "day" || m == "week").unwrap_or_else(|| "day".into()),
                "goal" => h.goal = v.as_f64().unwrap_or(0.0).max(0.0),
                "estimate" => h.estimate = v.as_f64().filter(|x| *x > 0.0),
                "punish" => h.punish = v.as_bool().unwrap_or(false),
                "grade" => h.grade = s().filter(|g| !g.is_empty()),
                "deleted" => h.deleted = v.as_bool().unwrap_or(false),
                _ => {}
            }
        }
    }
    by_id.into_values().collect()
}

/// Amount logged per Kwezt day (slips; undo entries are negative), and urges per day.
fn logs(events: &[Event], id: &str) -> (BTreeMap<NaiveDate, f64>, BTreeMap<NaiveDate, usize>, Option<i64>) {
    let mut slips: BTreeMap<NaiveDate, f64> = BTreeMap::new();
    let mut urges: BTreeMap<NaiveDate, usize> = BTreeMap::new();
    let mut last_slip: Option<i64> = None;
    for e in events {
        if let EventKind::HabitLogged { item, kind, amount } = &e.kind {
            if item != id {
                continue;
            }
            let d = day_of(e.at_ms);
            if kind == "slip" {
                // Sum first, clamp after the loop: events with the same at_ms may come in any order.
                *slips.entry(d).or_default() += amount;
                if *amount > 0.0 {
                    last_slip = Some(e.at_ms);
                }
            } else if kind == "urge" {
                *urges.entry(d).or_default() += 1;
            }
        }
    }
    for v in slips.values_mut() {
        *v = v.max(0.0);
    }
    (slips, urges, last_slip)
}

fn monday(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

fn w_of(h: &BadHabit, tables: &Tables) -> f64 {
    let g = h.grade.clone().unwrap_or_else(|| "easy".into());
    tables.difficulty.get(&g).copied().unwrap_or(1.0)
}

#[derive(Debug, Clone)]
pub struct Period {
    pub first: NaiveDate,
    pub count: f64,
    pub target: f64,
    pub kept: bool,
    pub favor: i64,
    pub debt: i64,
    pub streak: i64,
}

/// Where a bad habit stands: closed periods with their results, and the current state.
#[derive(Debug, Clone)]
pub struct Status {
    pub phase: &'static str,
    pub baseline_left_days: i64,
    pub b0: f64,
    pub bc: f64,
    pub target: f64,
    pub periods: Vec<Period>,
    pub streak: i64,
    pub best: i64,
    pub now_count: f64,
    pub now_first: NaiveDate,
    pub urges_today: usize,
    pub urges_total: usize,
    pub last_slip_ms: Option<i64>,
    pub w: f64,
}

/// Replays a habit from the day it was created to `today`.
pub fn status(h: &BadHabit, events: &[Event], today: NaiveDate, tables: &Tables) -> Status {
    let t = HabitTables::default();
    let r = &t.reduction;
    let dpp = h.days();
    let (slips, urges, last_slip) = logs(events, &h.id);
    let start = day_of(h.created_ms);
    let base_days = if !h.quit() && h.estimate.is_none() { r.baseline_days } else { 0 };
    let base_end = start + Duration::days(base_days);
    let count_on = |d: NaiveDate| slips.get(&d).copied().unwrap_or(0.0);
    let w = w_of(h, tables);
    let first_of = |d: NaiveDate| if dpp == 7 { monday(d) } else { d };
    let mut st = Status {
        phase: "active",
        baseline_left_days: 0,
        b0: 0.0,
        bc: 0.0,
        target: h.goal,
        periods: Vec::new(),
        streak: 0,
        best: 0,
        now_count: 0.0,
        now_first: first_of(today),
        urges_today: urges.get(&today).copied().unwrap_or(0),
        urges_total: urges.values().sum(),
        last_slip_ms: last_slip,
        w,
    };
    st.now_count = (0..dpp).map(|i| st.now_first + Duration::days(i)).filter(|d| *d <= today).map(count_on).sum();
    if today < base_end {
        st.phase = "baseline";
        st.baseline_left_days = (base_end - today).num_days();
        return st;
    }
    // Baseline: measured, estimated, or (quitting without an estimate) 1, so progress = 100 %.
    let measured: Vec<f64> = (0..base_days).map(|i| count_on(start + Duration::days(i))).collect();
    let mut b0 = match h.estimate {
        Some(e) => e,
        None if base_days > 0 => habits::baseline(&measured, dpp as f64, h.goal, r.step).B0,
        None => 1.0,
    };
    if b0 <= 0.0 {
        b0 = 1.0;
    }
    let mut target = if h.quit() { h.goal.min(b0) } else { h.goal.max(b0 * (1.0 - r.step)) };
    target = (target * 100.0).round() / 100.0;
    let mut bc = b0;
    // Closed periods: from the first full period after the baseline to the one before today's.
    let mut p = first_of(base_end);
    if p < base_end {
        p += Duration::days(dpp);
    }
    let (mut streak, mut best) = (0i64, 0i64);
    let mut kept_since_review = (0.0, 0.0);
    while p + Duration::days(dpp - 1) < today {
        let count: f64 = (0..dpp).map(|i| count_on(p + Duration::days(i))).sum();
        let mult = habits::streak_mult((streak + 1) * dpp, &StreakSettings::default(), &t);
        let res = habits::reduction_period(w, b0, bc, target, count, h.punish, h.grade.is_some(), mult, &t);
        if res.kept {
            streak += 1;
        } else {
            streak /= 2; // approved soft reset: a slip keeps half the streak
        }
        best = best.max(streak);
        st.periods.push(Period { first: p, count, target, kept: res.kept, favor: res.favor, debt: res.debt, streak });
        kept_since_review.1 += 1.0;
        if res.kept {
            kept_since_review.0 += 1.0;
        }
        let end = p + Duration::days(dpp - 1);
        // Weekly review on Sundays (cut-down mode only; quitting keeps the target at 0).
        if !h.quit() && end.weekday() == chrono::Weekday::Sun {
            let from = (end - Duration::days(r.recent_days - 1)).max(start);
            let recent: Vec<f64> = (0..=(end - from).num_days()).map(|i| count_on(from + Duration::days(i))).collect();
            let rv = habits::review(b0, target, &recent, dpp as f64, kept_since_review.0, kept_since_review.1, h.goal, r.step, &t);
            bc = rv.Bc;
            target = rv.L;
            kept_since_review = (0.0, 0.0);
        }
        p += Duration::days(dpp);
    }
    st.b0 = b0;
    st.bc = bc;
    st.target = target;
    st.streak = streak;
    st.best = best;
    st
}

fn tier_for(days: i64) -> &'static str {
    if days >= 90 {
        "legendary"
    } else if days >= 30 {
        "epic"
    } else {
        "rare"
    }
}

/// Pay-outs owed for closed periods and milestones (fixed ids; only the last 60 days).
pub fn settle(events: &[Event], device: &str, now_ms: i64, today: NaiveDate, tables: &Tables, rng: &mut Rng) -> Vec<Event> {
    let have: HashSet<&str> = events.iter().map(|e| e.id.as_str()).collect();
    let mut out = Vec::new();
    for h in habits(events).iter().filter(|h| !h.deleted) {
        let st = status(h, events, today, tables);
        let grade = h.grade.clone().unwrap_or_else(|| "easy".into());
        let mut prev_streak = 0;
        for p in &st.periods {
            let recent = (today - p.first).num_days() <= 60;
            let pid = format!("kw:bad:{}:{}", h.id, p.first);
            if recent && p.kept && p.favor > 0 && !have.contains(pid.as_str()) {
                out.push(Event::with_id(
                    pid.clone(),
                    device,
                    now_ms,
                    EventKind::TaskDone { title: format!("Clean: {}", h.title), grade: grade.clone(), favor: p.favor, source: Some(h.id.clone()), buffs: vec!["clean".into()] },
                ));
                let cid = format!("chest:{pid}");
                if !have.contains(cid.as_str()) {
                    let tier = crate::rewards::roll_tier(st.w, rng);
                    let (favor, shards, cards) = crate::rewards::roll_loot(tier, p.favor, rng);
                    out.push(Event::with_id(cid, device, now_ms, EventKind::ChestRolled { tier: tier.into(), source: pid.clone(), favor, shards, cards }));
                }
            }
            if recent && !p.kept && p.debt > 0 && !have.contains(format!("kw:badmiss:{}:{}", h.id, p.first).as_str()) {
                out.push(Event::with_id(
                    format!("kw:badmiss:{}:{}", h.id, p.first),
                    device,
                    now_ms,
                    EventKind::TaskMissed { title: format!("Over the limit: {}", h.title), grade: grade.clone(), debt: p.debt, source: Some(h.id.clone()) },
                ));
            }
            // Milestones: clean days in a row (periods x days), each once per habit.
            let days = p.streak * h.days();
            for m in MILESTONES {
                let id = format!("chest:clean:{}:{m}", h.id);
                if p.kept && days >= m && prev_streak * h.days() < m && !have.contains(id.as_str()) && !out.iter().any(|e: &Event| e.id == id) {
                    let (favor, shards, cards) = crate::rewards::roll_loot(tier_for(m), 100 + 5 * m.min(100), rng);
                    out.push(Event::with_id(id, device, now_ms, EventKind::ChestRolled { tier: tier_for(m).into(), source: format!("clean:{}:{m}", h.title), favor, shards, cards }));
                }
            }
            prev_streak = p.streak;
        }
    }
    out
}

fn new_id() -> String {
    format!("{PREFIX}{}", uuid::Uuid::new_v4().simple())
}

/// JSON commands: list, save, delete, slip, undo, urge. Returns (reply, events to append).
pub fn api(cmd: &str, arg: &Value, events: &[Event], device: &str, now_ms: i64, today: NaiveDate, tables: &Tables) -> Result<(Value, Vec<Event>), String> {
    let all = habits(events);
    let find = |arg: &Value| -> Result<BadHabit, String> {
        let id = arg.get("id").and_then(Value::as_str).ok_or("missing id")?;
        all.iter().find(|h| h.id == id && !h.deleted).cloned().ok_or_else(|| "that habit is gone".to_string())
    };
    match cmd {
        "list" => {
            let list: Vec<Value> = all.iter().filter(|h| !h.deleted).map(|h| habit_json(h, events, now_ms, today, tables)).collect();
            Ok((json!({"habits": list}), vec![]))
        }
        "save" => {
            let id = arg.get("id").and_then(Value::as_str).filter(|s| s.starts_with(PREFIX)).map(str::to_string).unwrap_or_else(new_id);
            let mut f = Map::new();
            for k in ["title", "mode", "unit", "period", "goal", "estimate", "punish", "grade"] {
                if let Some(v) = arg.get(k) {
                    f.insert(k.into(), v.clone());
                }
            }
            if f.get("title").and_then(Value::as_str).map(str::trim).unwrap_or("x").is_empty() {
                return Err("give the habit a name".into());
            }
            Ok((json!({"id": id}), vec![Event::new(device, EventKind::ItemSet { item: id, fields: f })]))
        }
        "delete" => {
            let h = find(arg)?;
            let mut f = Map::new();
            f.insert("deleted".into(), true.into());
            Ok((json!({}), vec![Event::new(device, EventKind::ItemSet { item: h.id, fields: f })]))
        }
        "slip" | "undo" => {
            let h = find(arg)?;
            let amount = arg.get("amount").and_then(Value::as_f64).unwrap_or(1.0).abs();
            let signed = if cmd == "undo" { -amount } else { amount };
            let ev = Event::new(device, EventKind::HabitLogged { item: h.id.clone(), kind: "slip".into(), amount: signed });
            let mut after = events.to_vec();
            after.push(ev.clone());
            let st = status(&h, &after, today, tables);
            let msg = if cmd == "undo" {
                "Taken back.".to_string()
            } else if st.phase == "baseline" {
                "Logged. Just keep counting honestly for now.".to_string()
            } else if st.now_count <= st.target + 1e-9 {
                format!("Logged. Still within today's limit ({} of {}).", fmt(st.now_count), fmt(st.target))
            } else {
                format!("Logged. That's honest, and honesty is how this works. Your best run ({} {}) stays, and a new clean {} starts soon.", st.best * h.days(), "days", if h.period == "week" { "week" } else { "day" })
            };
            Ok((json!({"message": msg, "habit": habit_json(&h, &after, now_ms, today, tables)}), vec![ev]))
        }
        "urge" => {
            let h = find(arg)?;
            let st = status(&h, events, today, tables);
            let mut out = vec![Event::new(device, EventKind::HabitLogged { item: h.id.clone(), kind: "urge".into(), amount: 1.0 })];
            let mut favor = 0;
            if st.urges_today < URGE_CAP_PER_DAY {
                let t = HabitTables::default();
                favor = habits::round_half_up(t.favor_per_w * st.w * 0.25).max(2);
                let grade = h.grade.clone().unwrap_or_else(|| "easy".into());
                out.push(Event::with_id(
                    format!("kw:urge:{}:{now_ms}", h.id),
                    device,
                    now_ms,
                    EventKind::TaskDone { title: format!("Urge resisted: {}", h.title), grade, favor, source: Some(h.id.clone()), buffs: vec!["urge".into()] },
                ));
            }
            let left = URGE_CAP_PER_DAY.saturating_sub(st.urges_today + 1);
            Ok((json!({"favor": favor, "urges_today": st.urges_today + 1, "paid_left_today": left, "title": h.title}), out))
        }
        other => Err(format!("unknown bad-habit command {other}")),
    }
}

fn fmt(x: f64) -> String {
    if (x - x.round()).abs() < 0.01 {
        format!("{}", x.round() as i64)
    } else {
        format!("{x:.1}")
    }
}

/// What the app shows for one habit.
pub fn habit_json(h: &BadHabit, events: &[Event], now_ms: i64, today: NaiveDate, tables: &Tables) -> Value {
    let st = status(h, events, today, tables);
    let t = HabitTables::default();
    let next_mult = habits::streak_mult((st.streak + 1) * h.days(), &StreakSettings::default(), &t);
    let pays = habits::reduction_period(st.w, st.b0, st.bc, st.target, 0.0, false, false, next_mult, &t).favor;
    let since = st.last_slip_ms.unwrap_or(h.created_ms);
    let streak_days = st.streak * h.days();
    let next_milestone = MILESTONES.iter().find(|m| **m > streak_days).copied();
    // Last 28 days: count per day, and whether each day was over the target (daily habits).
    let from = today - Duration::days(27);
    let (slips, _, _) = logs(events, &h.id);
    let days: Vec<f64> = (0..28).map(|i| slips.get(&(from + Duration::days(i))).copied().unwrap_or(0.0)).collect();
    let urge_favor = habits::round_half_up(t.favor_per_w * st.w * 0.25).max(2);
    json!({
        "id": h.id, "title": h.title, "mode": h.mode, "unit": h.unit, "period": h.period, "goal": h.goal,
        "estimate": h.estimate, "punish": h.punish, "grade": h.grade,
        "phase": st.phase, "baseline_left_days": st.baseline_left_days,
        "b0": st.b0, "normal": st.bc, "target": st.target,
        "now_count": st.now_count, "left": (st.target - st.now_count).max(0.0), "over": st.now_count > st.target + 1e-9,
        "streak": st.streak, "streak_days": streak_days, "best_days": st.best * h.days(),
        "clean_ms": (now_ms - since).max(0),
        "pays": if st.phase == "baseline" { 0 } else { pays },
        "next_milestone": next_milestone,
        "urges_today": st.urges_today, "urges_total": st.urges_total,
        "urge_favor": urge_favor, "urge_paid_left": URGE_CAP_PER_DAY.saturating_sub(st.urges_today),
        "from": from.to_string(), "days": days,
        "days_before_start": (day_of(h.created_ms) - from).num_days().clamp(0, 28),
        "kept": st.periods.iter().rev().take(28).filter(|p| p.kept).count(),
        "closed": st.periods.len().min(28),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Local, TimeZone};

    fn at(d: &str, h: u32) -> i64 {
        let day = NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap();
        Local.from_local_datetime(&day.and_hms_opt(h, 0, 0).unwrap()).single().unwrap().timestamp_millis()
    }
    fn set(id: &str, at_ms: i64, f: Value) -> Event {
        Event::with_id(format!("s{at_ms}{id}"), "d", at_ms, EventKind::ItemSet { item: id.into(), fields: f.as_object().unwrap().clone() })
    }
    fn slip(id: &str, at_ms: i64, n: f64) -> Event {
        Event::with_id(format!("l{at_ms}"), "d", at_ms, EventKind::HabitLogged { item: id.into(), kind: "slip".into(), amount: n })
    }
    fn day(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn quitting_pays_clean_days_and_milestones() {
        let tables = Tables::default();
        let id = "bad:smoke";
        let mut ev = vec![set(id, at("2026-11-01", 12), json!({"title": "Smoking", "mode": "quit"}))];
        // Clean 1-4 Nov, slip on the 5th, clean again 6-7.
        ev.push(slip(id, at("2026-11-05", 20), 1.0));
        let st = status(&habits(&ev)[0], &ev, day("2026-11-08"), &tables);
        assert_eq!(st.periods.len(), 7);
        assert!(st.periods[..4].iter().all(|p| p.kept && p.favor == 20)); // easy, quit: 10 x 1 x 2
        assert!(!st.periods[4].kept);
        assert_eq!(st.periods[4].debt, 0); // Debt is opt-in
        assert_eq!(st.periods[4].streak, 2); // soft reset keeps half of 4
        assert_eq!((st.streak, st.best), (4, 4));
        let mut rng = Rng::new(1);
        let out = settle(&ev, "d", 0, day("2026-11-08"), &tables, &mut rng);
        let paid = out.iter().filter(|e| e.id.starts_with("kw:bad:")).count();
        assert_eq!(paid, 6);
        let milestones: Vec<&str> = out.iter().filter(|e| e.id.starts_with("chest:clean:")).map(|e| e.id.as_str()).collect();
        assert_eq!(milestones, vec!["chest:clean:bad:smoke:1", "chest:clean:bad:smoke:3"]);
        // Settling again pays nothing new.
        let mut all = ev.clone();
        all.extend(out);
        assert!(settle(&all, "d", 0, day("2026-11-08"), &tables, &mut rng).is_empty());
    }

    #[test]
    fn undo_counts_even_when_it_sorts_before_the_slip() {
        let tables = Tables::default();
        let id = "bad:snack";
        let t = at("2026-11-03", 15);
        let mut ev = vec![set(id, at("2026-11-01", 12), json!({"title": "Snacking", "mode": "quit"}))];
        // Same millisecond: the undo comes first in the list.
        ev.push(Event::with_id("a-undo".into(), "d", t, EventKind::HabitLogged { item: id.into(), kind: "slip".into(), amount: -1.0 }));
        ev.push(Event::with_id("b-slip".into(), "d", t, EventKind::HabitLogged { item: id.into(), kind: "slip".into(), amount: 1.0 }));
        let (slips, _, _) = logs(&ev, id);
        assert_eq!(slips.get(&day_of(t)).copied().unwrap_or(0.0), 0.0);
        let st = status(&habits(&ev)[0], &ev, day("2026-11-04"), &tables);
        assert!(st.periods.iter().all(|p| p.kept));
    }

    #[test]
    fn cutting_down_starts_with_a_baseline_then_rewards_under_target() {
        let tables = Tables::default();
        let id = "bad:phone";
        let mut ev = vec![set(id, at("2026-11-01", 12), json!({"title": "Doomscrolling", "mode": "reduce", "unit": "minutes", "punish": true, "grade": "medium"}))];
        for i in 0..14 {
            ev.push(slip(id, at("2026-11-01", 12) + i * 86_400_000 + 3_600_000, 100.0));
        }
        let h = habits(&ev)[0].clone();
        let st = status(&h, &ev, day("2026-11-10"), &tables);
        assert_eq!(st.phase, "baseline");
        // 15 Nov: 80 min (under 90), 16 Nov: 120 min (worse than normal 100, punish on).
        ev.push(slip(id, at("2026-11-15", 12), 80.0));
        ev.push(slip(id, at("2026-11-16", 12), 120.0));
        let st = status(&h, &ev, day("2026-11-17"), &tables);
        assert_eq!(st.b0, 100.0);
        assert_eq!(st.periods.len(), 2);
        assert_eq!(st.periods[0].target, 90.0);
        // 15 Nov is a Sunday: the weekly review saw 1 of 1 kept and tightened the target 10 %.
        assert_eq!(st.target, 81.0);
        assert!(st.periods[0].kept);
        assert_eq!(st.periods[0].favor, 22); // 10 x 2 x 1.1
        assert_eq!(st.periods[1].debt, 12); // 6 x 2
    }

    #[test]
    fn urges_pay_up_to_a_daily_cap() {
        let tables = Tables::default();
        let id = "bad:x";
        let mut ev = vec![set(id, 1, json!({"title": "Snacking"}))];
        let today = day_of(crate::ledger::now_ms());
        let mut paid = 0;
        for i in 0..7 {
            let (r, out) = api("urge", &json!({"id": id}), &ev, "d", 1000 + i, today, &tables).unwrap();
            paid += r["favor"].as_i64().unwrap();
            for mut e in out {
                e.at_ms = crate::ledger::now_ms();
                ev.push(e);
            }
        }
        assert_eq!(paid, 5 * 3); // easy: 2.5 -> 3 each, 5 a day
    }
}
