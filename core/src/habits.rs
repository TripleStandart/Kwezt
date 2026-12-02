//! Recurring tasks and habits: the rules pinned down by `fixtures/habits/`.
//!
//! - Days: every rule works on Kwezt days, which start at `day_starts_at` (04:00).
//! - Recurring tasks: when an occurrence opens, is due and closes; its Favor and Debt
//!   (on time 10 × W, late 5 × W with the miss Debt cleared, missed 6 × W).
//! - Frequency habits ("2 a day", "5 in 2 weeks"): one period, extra reps, minimum gap,
//!   prorated start.
//! - Growing rewards: session length factor G, streak multiplier, streak break with shields.
//! - Bad habits: baseline, one period, the weekly review that moves the target.
//!
//! The numbers are the proposed defaults in `fixtures/habits/tables.json`. Every function is
//! pure; the app decides when to call them and records the results in the ledger.

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const DEFAULT_TABLES_JSON: &str = include_str!("../../fixtures/habits/tables.json");

#[derive(Debug, Clone, Deserialize)]
pub struct StreakGrowth {
    pub rate_per_day: f64,
    pub grow_after_days: i64,
    pub grow_until_days: Option<i64>,
    pub hard_cap_bonus: f64,
    pub reset: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReductionTable {
    pub baseline_days: i64,
    pub step: f64,
    pub review_every_days: i64,
    pub recent_days: i64,
    pub tighten_at: f64,
    pub relax_below: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SessionTable {
    pub no_max_cap_times_min: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HabitTables {
    pub favor_per_w: f64,
    pub debt_per_w: f64,
    pub day_starts_at: String,
    pub late_favor_factor: f64,
    pub extra_rep_favor_factor: f64,
    pub session: SessionTable,
    pub streak_growth: StreakGrowth,
    pub reduction: ReductionTable,
}

impl Default for HabitTables {
    fn default() -> Self {
        serde_json::from_str(DEFAULT_TABLES_JSON).expect("fixtures/habits/tables.json is valid")
    }
}

// ------------------------------------------------------------------ helpers

/// Half-up rounding, exact for the table values (same rule as the grading module).
pub fn round_half_up(x: f64) -> i64 {
    (x + 0.5 + 1e-9).floor() as i64
}

fn round2(x: f64) -> f64 {
    (x * 100.0 + 0.5 + 1e-9).floor() / 100.0
}

fn parse_day(s: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| format!("bad date {s:?}, expected YYYY-MM-DD"))
}

fn parse_time(s: &str) -> Result<NaiveDateTime, String> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S"))
        .map_err(|_| format!("bad time {s:?}, expected YYYY-MM-DDTHH:MM"))
}

fn boundary(s: &str) -> Result<Duration, String> {
    let (h, m) = s.split_once(':').ok_or_else(|| format!("bad day start {s:?}, expected HH:MM"))?;
    let h: i64 = h.parse().map_err(|_| format!("bad day start {s:?}"))?;
    let m: i64 = m.parse().map_err(|_| format!("bad day start {s:?}"))?;
    Ok(Duration::hours(h) + Duration::minutes(m))
}

/// The Kwezt day of a local time: before the day boundary it still belongs to yesterday.
pub fn kwezt_day(local: NaiveDateTime, day_starts_at: &str) -> Result<NaiveDate, String> {
    Ok((local - boundary(day_starts_at)?).date())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Every {
    pub n: i64,
    pub unit: Unit,
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 { NaiveDate::from_ymd_opt(year + 1, 1, 1) } else { NaiveDate::from_ymd_opt(year, month + 1, 1) };
    next.unwrap().pred_opt().unwrap().day()
}

/// Adds months, clamping to the month's last day (31 Jan + 1 month = 28 Feb).
pub fn add_months(anchor: NaiveDate, months: i64) -> NaiveDate {
    let total = anchor.month0() as i64 + months;
    let year = anchor.year() + total.div_euclid(12) as i32;
    let month = total.rem_euclid(12) as u32 + 1;
    let day = anchor.day().min(days_in_month(year, month));
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

pub fn add_units(anchor: NaiveDate, n: i64, unit: Unit) -> NaiveDate {
    match unit {
        Unit::Day => anchor + Duration::days(n),
        Unit::Week => anchor + Duration::weeks(n),
        Unit::Month => add_months(anchor, n),
        Unit::Year => add_months(anchor, 12 * n),
    }
}

// ------------------------------------------------------------------ recurring tasks: schedule

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Fixed,
    AfterDone,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Ends {
    #[serde(default)]
    pub until: Option<String>,
    #[serde(default)]
    pub count: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Recurrence {
    pub mode: Mode,
    pub every: Every,
    /// Weekdays (`mon` .. `sun`), only with unit `week`.
    #[serde(default)]
    pub on: Option<Vec<String>>,
    pub start: String,
    #[serde(default)]
    pub due_after_days: Option<i64>,
    #[serde(default)]
    pub ends: Option<Ends>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Occurrence {
    pub open: NaiveDate,
    pub due: Option<NaiveDate>,
    pub close: Option<NaiveDate>,
    /// After-done mode only: the day this occurrence was finished.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<Option<NaiveDate>>,
}

const WEEKDAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

fn fixed_opens(rec: &Recurrence, until: NaiveDate) -> Result<Vec<NaiveDate>, String> {
    let start = parse_day(&rec.start)?;
    let (n, unit) = (rec.every.n.max(1), rec.every.unit);
    let mut out = Vec::new();
    match rec.on.as_deref().filter(|v| !v.is_empty()) {
        Some(on) => {
            if unit != Unit::Week {
                return Err("'on' weekdays need unit 'week'".into());
            }
            let mut wds: Vec<i64> = on
                .iter()
                .map(|w| WEEKDAYS.iter().position(|x| x == w).map(|i| i as i64).ok_or_else(|| format!("unknown weekday {w:?}")))
                .collect::<Result<_, _>>()?;
            wds.sort();
            let week0 = start - Duration::days(start.weekday().num_days_from_monday() as i64);
            let mut k = 0;
            loop {
                let week = week0 + Duration::weeks(k * n);
                if week > until {
                    break;
                }
                for wd in &wds {
                    let day = week + Duration::days(*wd);
                    if start <= day && day <= until {
                        out.push(day);
                    }
                }
                k += 1;
            }
        }
        None => {
            let mut k = 0;
            loop {
                let day = add_units(start, k * n, unit);
                if day > until {
                    break;
                }
                out.push(day);
                k += 1;
            }
        }
    }
    Ok(out)
}

/// The occurrences that open between `from` and `to` (inclusive). For after-done mode,
/// `done` lists the days the occurrences were finished, in order.
pub fn occurrences(rec: &Recurrence, from: NaiveDate, to: NaiveDate, done: &[NaiveDate]) -> Result<Vec<Occurrence>, String> {
    let ends = rec.ends.clone().unwrap_or_default();
    let after = rec.due_after_days;
    let mut out = Vec::new();
    match rec.mode {
        Mode::Fixed => {
            // The close day is always the next opening of the unlimited series, so the last
            // occurrence before `until` or `count` ends the series gets the same deadline.
            let full = fixed_opens(rec, to + Duration::days(800))?;
            let mut series = full.clone();
            if let Some(u) = &ends.until {
                let u = parse_day(u)?;
                series.retain(|o| *o <= u);
            }
            if let Some(c) = ends.count {
                series.truncate(c);
            }
            for (i, op) in series.iter().enumerate() {
                if *op < from || *op > to {
                    continue;
                }
                let close = full.get(i + 1).copied();
                let last_due = close.map(|c| c - Duration::days(1));
                let due = match after {
                    None => last_due,
                    Some(a) => {
                        let d = *op + Duration::days(a);
                        Some(match last_due {
                            Some(l) if d > l => l,
                            _ => d,
                        })
                    }
                };
                out.push(Occurrence { open: *op, due, close, done: None });
            }
        }
        Mode::AfterDone => {
            let mut op = parse_day(&rec.start)?;
            let mut i = 0;
            while op <= to {
                let due = after.map(|a| op + Duration::days(a));
                let fin = done.get(i).copied();
                if op >= from {
                    out.push(Occurrence { open: op, due, close: None, done: Some(fin) });
                }
                let Some(fin) = fin else { break };
                op = add_units(fin, rec.every.n.max(1), rec.every.unit);
                i += 1;
                if ends.count.is_some_and(|c| i >= c) {
                    break;
                }
            }
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------ recurring tasks: one occurrence

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OccurrenceState {
    OnTime,
    Late,
    Missed,
    Overdue,
    Open,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OccurrenceResult {
    pub state: OccurrenceState,
    pub favor: i64,
    pub debt: i64,
    pub debt_cleared: i64,
}

/// Favor and Debt of one occurrence as of `today`.
pub fn occurrence_result(
    w: f64,
    punishable: bool,
    due: Option<NaiveDate>,
    close: Option<NaiveDate>,
    done: Option<NaiveDate>,
    today: NaiveDate,
    recharge_every_days: Option<i64>,
    t: &HabitTables,
) -> OccurrenceResult {
    let miss_debt = if punishable { round_half_up(t.debt_per_w * w) } else { 0 };
    // A tick after the occurrence closed, or in the future, does not count.
    let done = done.filter(|d| close.map_or(true, |c| *d < c) && *d <= today);
    let charges_until = |last: NaiveDate| -> i64 {
        match due {
            Some(due) if last > due => match recharge_every_days.filter(|r| *r > 0) {
                None => 1,
                Some(r) => 1 + (last - due - Duration::days(1)).num_days() / r,
            },
            _ => 0,
        }
    };
    let r = |state, favor, debt, debt_cleared| OccurrenceResult { state, favor, debt, debt_cleared };
    match done {
        Some(d) if due.map_or(true, |due| d <= due) => r(OccurrenceState::OnTime, round_half_up(t.favor_per_w * w), 0, 0),
        Some(d) => {
            let charged = charges_until(d) * miss_debt;
            r(OccurrenceState::Late, round_half_up(t.favor_per_w * t.late_favor_factor * w), charged, charged)
        }
        None => match close {
            Some(c) if today >= c => r(OccurrenceState::Missed, 0, charges_until(c - Duration::days(1)) * miss_debt, 0),
            _ => {
                let state = if due.is_some_and(|d| today > d) { OccurrenceState::Overdue } else { OccurrenceState::Open };
                r(state, 0, charges_until(today) * miss_debt, 0)
            }
        },
    }
}

// ------------------------------------------------------------------ frequency habits

#[derive(Debug, Clone, Deserialize)]
pub struct FrequencyTarget {
    pub times: i64,
    pub per: Every,
    pub anchor: String,
    #[serde(default)]
    pub min_gap_hours: Option<f64>,
}

/// The calendar period (first day, last day) of a frequency target that contains `day`.
pub fn period_of(target: &FrequencyTarget, day: NaiveDate) -> Result<(NaiveDate, NaiveDate), String> {
    let anchor = parse_day(&target.anchor)?;
    let (n, unit) = (target.per.n.max(1), target.per.unit);
    let mut k = 0;
    if day >= anchor {
        while add_units(anchor, (k + 1) * n, unit) <= day {
            k += 1;
        }
    } else {
        while add_units(anchor, k * n, unit) > day {
            k -= 1;
        }
    }
    Ok((add_units(anchor, k * n, unit), add_units(anchor, (k + 1) * n, unit) - Duration::days(1)))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PeriodResult {
    pub period_first: NaiveDate,
    pub period_last: NaiveDate,
    pub required: i64,
    pub counted: i64,
    /// Favor for each rep, in time order (0 once extra reps run out).
    pub rep_favor: Vec<i64>,
    pub met: bool,
    pub debt: i64,
}

#[allow(clippy::too_many_arguments)]
pub fn frequency_period(
    target: &FrequencyTarget,
    period_containing: NaiveDate,
    reps: &[NaiveDateTime],
    w: f64,
    punishable: bool,
    streak_mult: f64,
    habit_start: Option<NaiveDate>,
    frozen: bool,
    day_starts_at: &str,
    t: &HabitTables,
) -> Result<PeriodResult, String> {
    let (first, last) = period_of(target, period_containing)?;
    let start = habit_start.unwrap_or(first);
    let days_in = (last - first).num_days() + 1;
    let required = if frozen {
        0
    } else if start > first {
        let remaining = (last - start).num_days() + 1;
        (target.times * remaining + days_in - 1) / days_in
    } else {
        target.times
    };
    let gap = Duration::minutes((target.min_gap_hours.unwrap_or(0.0) * 60.0).round() as i64);
    let extra_cap = if required > 0 { required } else { target.times };
    let full = round_half_up(t.favor_per_w * w * streak_mult);
    let extra_favor = round_half_up(t.favor_per_w * w * t.extra_rep_favor_factor);
    let mut sorted = reps.to_vec();
    sorted.sort();
    let (mut counted, mut extra, mut favors, mut last_counted) = (0, 0, Vec::new(), None::<NaiveDateTime>);
    for ts in sorted {
        let day = kwezt_day(ts, day_starts_at)?;
        if day < first || day > last {
            continue;
        }
        let spaced = last_counted.map_or(true, |l| ts - l >= gap);
        if counted < required && spaced {
            counted += 1;
            last_counted = Some(ts);
            favors.push(full);
        } else if extra < extra_cap {
            extra += 1;
            favors.push(extra_favor);
        } else {
            favors.push(0);
        }
    }
    let missing = (required - counted).max(0);
    let debt = if punishable { round_half_up(t.debt_per_w * w * missing as f64) } else { 0 };
    Ok(PeriodResult { period_first: first, period_last: last, required, counted, rep_favor: favors, met: counted >= required, debt })
}

// ------------------------------------------------------------------ growing rewards

/// Optional per-habit streak settings; missing values come from the tables.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct StreakSettings {
    #[serde(default)]
    pub rate: Option<f64>,
    #[serde(default)]
    pub grow_after_days: Option<i64>,
    /// `Some(None)` (JSON null) means "no maximum day": the bonus stops at the hard cap.
    #[serde(default, deserialize_with = "explicit_null")]
    pub grow_until_days: Option<Option<i64>>,
}

fn explicit_null<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<i64>>, D::Error> {
    Ok(Some(Option::<i64>::deserialize(d)?))
}

/// Streak multiplier: 1 + rate per streak day after `grow_after_days`, up to `grow_until_days`.
pub fn streak_mult(streak_days: i64, s: &StreakSettings, t: &HabitTables) -> f64 {
    let g = &t.streak_growth;
    let rate = s.rate.unwrap_or(g.rate_per_day);
    let after = s.grow_after_days.unwrap_or(g.grow_after_days);
    let until = s.grow_until_days.unwrap_or(g.grow_until_days);
    let cap = match until {
        Some(u) => rate * (u - after) as f64,
        None => g.hard_cap_bonus,
    };
    1.0 + (rate * (streak_days - after).max(0) as f64).min(cap)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionResult {
    pub counts: bool,
    #[serde(rename = "G")]
    pub g: f64,
    pub favor: i64,
}

/// A timed session: shorter than the minimum is not a rep; otherwise G = sqrt(minutes / min).
pub fn session(w: f64, min_minutes: f64, max_minutes: Option<f64>, minutes: f64, streak_mult: f64, t: &HabitTables) -> SessionResult {
    if minutes < min_minutes || min_minutes <= 0.0 {
        return SessionResult { counts: false, g: 0.0, favor: 0 };
    }
    let cap = max_minutes.unwrap_or(t.session.no_max_cap_times_min * min_minutes);
    let g = (minutes.min(cap) / min_minutes).sqrt();
    SessionResult { counts: true, g, favor: round_half_up(t.favor_per_w * w * streak_mult * g) }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StreakState {
    pub streak_days: i64,
    pub shields: i64,
    pub best: i64,
}

/// A missed day: a shield absorbs it; otherwise the streak keeps half (soft) or resets (hard).
pub fn streak_break(streak_days: i64, shields: i64, best: i64, reset: Option<&str>, t: &HabitTables) -> StreakState {
    let best = best.max(streak_days);
    if shields > 0 {
        return StreakState { streak_days, shields: shields - 1, best };
    }
    let soft = reset.unwrap_or(&t.streak_growth.reset) == "soft";
    StreakState { streak_days: if soft { streak_days / 2 } else { 0 }, shields: 0, best }
}

// ------------------------------------------------------------------ bad habits

#[derive(Debug, Clone, PartialEq, Serialize)]
#[allow(non_snake_case)]
pub struct Baseline {
    pub B0: f64,
    pub Bc: f64,
    pub L: f64,
}

fn mean_per_period(counts: &[f64], days_per_period: f64) -> f64 {
    if counts.is_empty() {
        return 0.0;
    }
    counts.iter().sum::<f64>() / (counts.len() as f64 / days_per_period)
}

/// After the logging-only baseline: B0 = mean per period, first target 10 % below it.
pub fn baseline(counts: &[f64], days_per_period: f64, goal: f64, step: f64) -> Baseline {
    let b0 = round2(mean_per_period(counts, days_per_period));
    Baseline { B0: b0, Bc: b0, L: round2(goal.max(b0 * (1.0 - step))) }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReductionPeriod {
    pub kept: bool,
    pub favor: i64,
    pub debt: i64,
}

/// One period of a bad habit. Debt only when worse than the current normal and punishment is on.
#[allow(non_snake_case, clippy::too_many_arguments)]
pub fn reduction_period(w: f64, B0: f64, Bc: f64, L: f64, count: f64, punish: bool, punishable: bool, streak_mult: f64, t: &HabitTables) -> ReductionPeriod {
    if count <= L + 1e-9 {
        let progress = if B0 > 0.0 { 1.0 + (B0 - L) / B0 } else { 1.0 };
        return ReductionPeriod { kept: true, favor: round_half_up(t.favor_per_w * w * progress * streak_mult), debt: 0 };
    }
    let debt = if count > Bc && punish && punishable { round_half_up(t.debt_per_w * w) } else { 0 };
    ReductionPeriod { kept: false, favor: 0, debt }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ReviewAction {
    Tighten,
    Relax,
    Hold,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[allow(non_snake_case)]
pub struct Review {
    pub action: ReviewAction,
    pub Bc: f64,
    pub L: f64,
}

/// The weekly review: tighten at 80 % kept, ease back below 50 %, never above Bc or below the goal.
#[allow(non_snake_case, clippy::too_many_arguments)]
pub fn review(B0: f64, L: f64, recent: &[f64], days_per_period: f64, kept: f64, periods: f64, goal: f64, step: f64, t: &HabitTables) -> Review {
    let bc = round2(B0.min(mean_per_period(recent, days_per_period)));
    let ratio = if periods > 0.0 { kept / periods } else { 0.0 };
    let (action, l) = if ratio >= t.reduction.tighten_at - 1e-12 {
        (ReviewAction::Tighten, goal.max(round2(L * (1.0 - step))))
    } else if ratio < t.reduction.relax_below - 1e-12 {
        (ReviewAction::Relax, bc.min(round2(L / (1.0 - step))))
    } else {
        (ReviewAction::Hold, L)
    };
    Review { action, Bc: bc, L: goal.max(l.min(bc)) }
}

// ------------------------------------------------------------------ fixture adapter

fn opt_day(v: &Value, k: &str) -> Result<Option<NaiveDate>, String> {
    v.get(k).and_then(Value::as_str).map(parse_day).transpose()
}

fn req_day(v: &Value, k: &str) -> Result<NaiveDate, String> {
    opt_day(v, k)?.ok_or_else(|| format!("missing {k}"))
}

fn num(v: &Value, k: &str) -> Result<f64, String> {
    v.get(k).and_then(Value::as_f64).ok_or_else(|| format!("missing number {k}"))
}

fn num_or(v: &Value, k: &str, default: f64) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(default)
}

fn flag(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

fn nums(v: &Value, k: &str) -> Vec<f64> {
    v.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default()
}

fn to_json<T: Serialize>(x: T) -> Result<Value, String> {
    serde_json::to_value(x).map_err(|e| e.to_string())
}

/// Runs one fixture case: `suite` is a file name in `fixtures/habits/`, `input` a case's input.
/// Used by the `kwezt-habits` binary (for `check_habits.py --impl`) and the Rust tests.
pub fn run_fixture(suite: &str, t: &HabitTables, input: &Value) -> Result<Value, String> {
    let day_start = input.get("day_starts_at").and_then(Value::as_str).unwrap_or(&t.day_starts_at).to_string();
    match suite {
        "day" => {
            let ts = parse_time(input.get("timestamp").and_then(Value::as_str).ok_or("missing timestamp")?)?;
            to_json(serde_json::json!({ "day": kwezt_day(ts, &day_start)? }))
        }
        "occurrences" => {
            let rec: Recurrence = serde_json::from_value(input["recurrence"].clone()).map_err(|e| e.to_string())?;
            let done: Vec<NaiveDate> = input
                .get("done")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(parse_day).collect::<Result<_, _>>())
                .transpose()?
                .unwrap_or_default();
            let list = occurrences(&rec, req_day(input, "from")?, req_day(input, "to")?, &done)?;
            to_json(serde_json::json!({ "occurrences": list }))
        }
        "occurrence" => to_json(occurrence_result(
            num(input, "W")?,
            flag(input, "punishable"),
            opt_day(input, "due")?,
            opt_day(input, "close")?,
            opt_day(input, "done")?,
            req_day(input, "evaluate_on")?,
            input.get("recharge_every_days").and_then(Value::as_i64),
            t,
        )),
        "frequency" => {
            let target: FrequencyTarget = serde_json::from_value(input["target"].clone()).map_err(|e| e.to_string())?;
            let reps: Vec<NaiveDateTime> = input
                .get("reps")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(parse_time).collect::<Result<_, _>>())
                .transpose()?
                .unwrap_or_default();
            to_json(frequency_period(
                &target,
                req_day(input, "period_containing")?,
                &reps,
                num(input, "W")?,
                flag(input, "punishable"),
                num_or(input, "streak_mult", 1.0),
                opt_day(input, "habit_start")?,
                flag(input, "frozen"),
                &day_start,
                t,
            )?)
        }
        "growth" => match input.get("op").and_then(Value::as_str).unwrap_or("") {
            "session" => to_json(session(
                num(input, "W")?,
                num(input, "min_minutes")?,
                input.get("max_minutes").and_then(Value::as_f64),
                num(input, "minutes")?,
                num_or(input, "streak_mult", 1.0),
                t,
            )),
            "streak_mult" => {
                let s: StreakSettings = serde_json::from_value(input.clone()).map_err(|e| e.to_string())?;
                let days = input.get("streak_days").and_then(Value::as_i64).ok_or("missing streak_days")?;
                to_json(serde_json::json!({ "mult": streak_mult(days, &s, t) }))
            }
            "break" => {
                let i = |k: &str| input.get(k).and_then(Value::as_i64).unwrap_or(0);
                to_json(streak_break(i("streak_days"), i("shields"), i("best"), input.get("reset").and_then(Value::as_str), t))
            }
            other => Err(format!("unknown growth op {other:?}")),
        },
        "reduction" => {
            let step = num_or(input, "step", t.reduction.step);
            let goal = num_or(input, "goal", 0.0);
            let per = num_or(input, "days_per_period", 1.0);
            match input.get("op").and_then(Value::as_str).unwrap_or("") {
                "baseline" => to_json(baseline(&nums(input, "counts"), per, goal, step)),
                "period" => to_json(reduction_period(
                    num(input, "W")?,
                    num(input, "B0")?,
                    num(input, "Bc")?,
                    num(input, "L")?,
                    num(input, "count")?,
                    flag(input, "punish"),
                    flag(input, "punishable"),
                    num_or(input, "streak_mult", 1.0),
                    t,
                )),
                "review" => to_json(review(
                    num(input, "B0")?,
                    num(input, "L")?,
                    &nums(input, "recent_counts"),
                    per,
                    num(input, "kept")?,
                    num(input, "periods")?,
                    goal,
                    step,
                    t,
                )),
                other => Err(format!("unknown reduction op {other:?}")),
            }
        }
        other => Err(format!("unknown suite {other:?}")),
    }
}
