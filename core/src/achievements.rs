//! Achievements as event sources (design doc, Tier 1.5 layer 4): RetroAchievements unlocks pay
//! a small Favor bonus, capped per day so gaming never out-earns real tasks.
//!
//! Each unlock becomes a `TaskDone` with the fixed id `ra:ach:<achievement id>` and source
//! `ra:<achievement id>`, so pulling twice, or on two devices, never pays twice.
//!
//! PROVISIONAL numbers (games.json can change them): Favor = half the achievement's points,
//! rounded up, at least 1; at most 50 Favor a day from achievements.

use crate::ledger::{Event, EventKind};
use chrono::{Local, NaiveDateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AchievementRules {
    /// Favor per achievement point (provisional 0.5).
    pub favor_per_point: f64,
    /// Most Favor a day from achievements (provisional 50).
    pub daily_cap: i64,
}

impl Default for AchievementRules {
    fn default() -> Self {
        AchievementRules { favor_per_point: 0.5, daily_cap: 50 }
    }
}

/// One unlock as the RetroAchievements Web API reports it
/// (`API_GetUserRecentAchievements.php`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RaUnlock {
    #[serde(rename = "AchievementID")]
    pub id: u64,
    #[serde(rename = "Title")]
    pub title: String,
    #[serde(rename = "Points", default)]
    pub points: i64,
    #[serde(rename = "GameTitle", default)]
    pub game: String,
    /// "YYYY-MM-DD HH:MM:SS", server time (UTC).
    #[serde(rename = "Date", default)]
    pub date: String,
    #[serde(rename = "HardcoreMode", default)]
    pub hardcore: serde_json::Value,
}

pub fn parse_ra(json: &str) -> Result<Vec<RaUnlock>, String> {
    serde_json::from_str(json).map_err(|e| format!("unexpected answer from RetroAchievements: {e}"))
}

pub fn ra_url(user: &str, key: &str, minutes: u32) -> String {
    let enc = |s: &str| -> String {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    format!("https://retroachievements.org/API/API_GetUserRecentAchievements.php?u={}&y={}&m={minutes}", enc(user), enc(key))
}

fn unlock_ms(date: &str, fallback: i64) -> i64 {
    NaiveDateTime::parse_from_str(date, "%Y-%m-%d %H:%M:%S").map(|d| Utc.from_utc_datetime(&d).timestamp_millis()).unwrap_or(fallback)
}

fn local_day(ms: i64) -> Option<chrono::NaiveDate> {
    Local.timestamp_millis_opt(ms).single().map(|d| d.date_naive())
}

/// Favor already paid by achievements on the local day of `ms`.
fn paid_on_day(events: &[Event], ms: i64) -> i64 {
    let day = local_day(ms);
    events
        .iter()
        .filter(|e| local_day(e.at_ms) == day)
        .filter_map(|e| match &e.kind {
            EventKind::TaskDone { favor, source: Some(s), .. } if s.starts_with("ra:") || s.starts_with("steam:") => Some(*favor),
            _ => None,
        })
        .sum()
}

/// New events for unlocks not paid yet. Unlocks over the daily cap are still recorded (0
/// Favor), so they are not paid later either.
pub fn plan_ra(unlocks: &[RaUnlock], existing: &[Event], device: &str, rules: &AchievementRules, now_ms: i64) -> Vec<Event> {
    let known: HashSet<&str> = existing.iter().map(|e| e.id.as_str()).collect();
    let mut all: Vec<Event> = existing.to_vec();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut sorted: Vec<&RaUnlock> = unlocks.iter().collect();
    sorted.sort_by_key(|u| unlock_ms(&u.date, now_ms));
    for u in sorted {
        let id = format!("ra:ach:{}", u.id);
        if known.contains(id.as_str()) || !seen.insert(id.clone()) {
            continue;
        }
        let at = unlock_ms(&u.date, now_ms).min(now_ms);
        let want = ((u.points.max(0) as f64 * rules.favor_per_point).ceil() as i64).max(1);
        let room = (rules.daily_cap - paid_on_day(&all, at)).max(0);
        let favor = want.min(room);
        let game = if u.game.is_empty() { String::new() } else { format!(" ({})", u.game) };
        let ev = Event::with_id(
            id,
            device,
            at,
            EventKind::TaskDone { title: format!("Achievement: {}{game}", u.title), grade: "achievement".into(), favor, source: Some(format!("ra:{}", u.id)) },
        );
        all.push(ev.clone());
        out.push(ev);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"[
      {"Date":"2026-12-02 10:04:50","HardcoreMode":1,"AchievementID":98012,"Title":"Beginner I","Description":"d",
       "BadgeName":"108302","Points":5,"TrueRatio":25,"Type":null,"Author":"jos","GameTitle":"Pokemon Pinball mini",
       "GameIcon":"/Images/028399.png","GameID":14715,"ConsoleName":"Pokemon Mini","BadgeURL":"/Badge/108302.png","GameURL":"/game/14715"},
      {"Date":"2026-12-02 10:10:00","HardcoreMode":0,"AchievementID":5,"Title":"Big one","Points":100,"GameTitle":"G"}
    ]"#;

    #[test]
    fn pays_once_with_daily_cap() {
        let u = parse_ra(SAMPLE).unwrap();
        assert_eq!(u.len(), 2);
        let now = unlock_ms("2026-12-02 11:00:00", 0);
        let ev = plan_ra(&u, &[], "d", &AchievementRules::default(), now);
        assert_eq!(ev.len(), 2);
        assert!(matches!(&ev[0].kind, EventKind::TaskDone { favor: 3, title, .. } if title == "Achievement: Beginner I (Pokemon Pinball mini)"));
        assert!(matches!(&ev[1].kind, EventKind::TaskDone { favor: 47, .. })); // capped: 50 - 3
        assert_eq!(ev[0].id, "ra:ach:98012");
        // Pulling again pays nothing.
        assert!(plan_ra(&u, &ev, "d", &AchievementRules::default(), now).is_empty());
    }

    #[test]
    fn url_is_encoded() {
        assert_eq!(ra_url("a b", "k&1", 60), "https://retroachievements.org/API/API_GetUserRecentAchievements.php?u=a%20b&y=k%261&m=60");
    }
}
