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
    /// Off by default: in Kwezt, Favor only comes from tasks and habits, never from gaming
    /// (design rule, 2026-12-02). `true` turns the achievement bonus on for testing only.
    pub test_mode: bool,
    /// Favor per achievement point in test mode (0.5).
    pub favor_per_point: f64,
    /// Most Favor a day from achievements in test mode (50), RetroAchievements and Steam together.
    pub daily_cap: i64,
    /// Favor per Steam achievement in test mode; Steam has no points (5).
    pub steam_favor: i64,
}

impl Default for AchievementRules {
    fn default() -> Self {
        AchievementRules { test_mode: false, favor_per_point: 0.5, daily_cap: 50, steam_favor: 5 }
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
            EventKind::TaskDone { title: format!("Achievement: {}{game}", u.title), grade: "achievement".into(), favor, source: Some(format!("ra:{}", u.id)), buffs: vec![] },
        );
        all.push(ev.clone());
        out.push(ev);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Steam (Web API with the player's own key, so a private profile works too).

pub const STEAM_API: &str = "https://api.steampowered.com";

pub fn steam_recent_url(steamid: &str, key: &str) -> String {
    format!("{STEAM_API}/IPlayerService/GetRecentlyPlayedGames/v1/?key={key}&steamid={steamid}")
}

pub fn steam_achievements_url(steamid: &str, key: &str, appid: u64) -> String {
    format!("{STEAM_API}/ISteamUserStats/GetPlayerAchievements/v1/?key={key}&steamid={steamid}&appid={appid}&l=english")
}

/// App ids and names of games played in the last two weeks.
pub fn parse_steam_recent(json: &str) -> Result<Vec<(u64, String)>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("unexpected answer from Steam: {e}"))?;
    Ok(v["response"]["games"]
        .as_array()
        .map(|a| a.iter().filter_map(|g| Some((g["appid"].as_u64()?, g["name"].as_str().unwrap_or("").to_string()))).collect())
        .unwrap_or_default())
}

#[derive(Debug, Clone, PartialEq)]
pub struct SteamUnlock {
    pub appid: u64,
    pub apiname: String,
    pub name: String,
    pub game: String,
    pub unlock_ms: i64,
}

/// Unlocked achievements of one game. A game without achievements answers `success: false`;
/// that is just an empty list.
pub fn parse_steam_achievements(json: &str, appid: u64) -> Result<Vec<SteamUnlock>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("unexpected answer from Steam: {e}"))?;
    let ps = &v["playerstats"];
    let game = ps["gameName"].as_str().unwrap_or("").to_string();
    Ok(ps["achievements"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|x| x["achieved"].as_i64() == Some(1))
                .filter_map(|x| {
                    let apiname = x["apiname"].as_str()?.to_string();
                    Some(SteamUnlock {
                        appid,
                        name: x["name"].as_str().unwrap_or(&apiname).to_string(),
                        apiname,
                        game: game.clone(),
                        unlock_ms: x["unlocktime"].as_i64().unwrap_or(0) * 1000,
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

/// Events for Steam unlocks after `since_ms` that were not paid yet (same daily cap as above).
pub fn plan_steam(unlocks: &[SteamUnlock], existing: &[Event], device: &str, rules: &AchievementRules, since_ms: i64, now_ms: i64) -> Vec<Event> {
    let known: HashSet<&str> = existing.iter().map(|e| e.id.as_str()).collect();
    let mut all: Vec<Event> = existing.to_vec();
    let mut out = Vec::new();
    let mut sorted: Vec<&SteamUnlock> = unlocks.iter().filter(|u| u.unlock_ms >= since_ms).collect();
    sorted.sort_by_key(|u| u.unlock_ms);
    for u in sorted {
        let id = format!("steam:ach:{}:{}", u.appid, u.apiname);
        if known.contains(id.as_str()) || out.iter().any(|e: &Event| e.id == id) {
            continue;
        }
        let at = u.unlock_ms.min(now_ms);
        let room = (rules.daily_cap - paid_on_day(&all, at)).max(0);
        let favor = rules.steam_favor.max(1).min(room);
        let game = if u.game.is_empty() { String::new() } else { format!(" ({})", u.game) };
        let ev = Event::with_id(
            id,
            device,
            at,
            EventKind::TaskDone {
                title: format!("Achievement: {}{game}", u.name),
                grade: "achievement".into(),
                favor,
                source: Some(format!("steam:{}:{}", u.appid, u.apiname)),
                buffs: vec![],
            },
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
    fn steam_unlocks() {
        let recent = r#"{"response":{"total_count":1,"games":[{"appid":620,"name":"Portal 2","playtime_2weeks":30}]}}"#;
        assert_eq!(parse_steam_recent(recent).unwrap(), vec![(620, "Portal 2".to_string())]);
        assert!(parse_steam_recent(r#"{"response":{}}"#).unwrap().is_empty());
        let ach = r#"{"playerstats":{"steamID":"1","gameName":"Portal 2","achievements":[
            {"apiname":"A","achieved":1,"unlocktime":2000000000,"name":"Wake Up Call"},
            {"apiname":"B","achieved":0,"unlocktime":0},
            {"apiname":"OLD","achieved":1,"unlocktime":1000}],"success":true}}"#;
        let u = parse_steam_achievements(ach, 620).unwrap();
        assert_eq!(u.len(), 2);
        assert!(parse_steam_achievements(r#"{"playerstats":{"error":"Requested app has no stats","success":false}}"#, 1).unwrap().is_empty());
        let now = 2_000_000_100_000;
        let ev = plan_steam(&u, &[], "d", &AchievementRules::default(), 1_999_000_000_000, now);
        assert_eq!(ev.len(), 1); // OLD is from before linking
        assert_eq!(ev[0].id, "steam:ach:620:A");
        assert!(matches!(&ev[0].kind, EventKind::TaskDone { favor: 5, title, .. } if title == "Achievement: Wake Up Call (Portal 2)"));
        assert!(plan_steam(&u, &ev, "d", &AchievementRules::default(), 1_999_000_000_000, now).is_empty());
    }

    #[test]
    fn url_is_encoded() {
        assert_eq!(ra_url("a b", "k&1", 60), "https://retroachievements.org/API/API_GetUserRecentAchievements.php?u=a%20b&y=k%261&m=60");
    }
}
