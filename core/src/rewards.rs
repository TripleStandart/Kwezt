//! Rewards: everything that makes finishing a task feel good, computed from the ledger.
//!
//! - **Buffs** raise the Favor of one finish: today's Bounty (+50 %), a Combo (tasks within
//!   2 hours of each other, +10 % per step up to +50 %), Early (before its day or time, +10 %),
//!   Focused (a focus session on it today, +20 %) and active Boon cards. Late finishes get none.
//! - **Chests** drop for every finish that pays Favor (tier weighted by the task's worth W), for
//!   each new level and for a clean week. Contents are rolled when the chest drops (so all
//!   devices agree) and count once it is opened in the app. Randomness lives only here.
//! - **Boon cards** come from chests: Momentum, Double up, Pardon, Coupon.
//! - **Levels** come from XP (every Favor point ever earned); each level drops a chest.
//! - **Badges** are computed from history (bronze, silver, gold) and never taken away.
//! - **Shop**: your own real-life rewards, playtime, in-game claims (setting `shop`), plus
//!   built-in cosmetics bought with Shards. Debt of 100 or more raises Favor prices by 25 %.
//! - **The Collector**: a punishable miss takes your newest unenjoyed reward and holds it for
//!   72 hours. Finish the task late or pay a ransom (half its price) to get it back; otherwise
//!   it is destroyed. Cosmetics, badges and playtime are never taken. Purely derived from the
//!   ledger, so every device sees the same holds.
//!
//! Every function here is pure (events in, events and JSON out); the app front ends append the
//! returned events.

use crate::grading::Tables;
use crate::items::{self, Task, SOURCE_PREFIX};
use crate::ledger::{balance, Event, EventKind};
use crate::views;
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone, Timelike};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const HOLD_MS: i64 = 72 * 3_600_000;
pub const COMBO_WINDOW_MS: i64 = 2 * 3_600_000;
/// Debt from which Favor prices in the shop rise by 25 % (Debt tier 2).
pub const PRICE_TIER_DEBT: i64 = 100;

// ------------------------------------------------------------------ randomness

/// Small, fast random numbers (splitmix64). Seeded from the OS for real rolls, fixed in tests.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }
    pub fn from_entropy() -> Self {
        Rng::new(uuid::Uuid::new_v4().as_u128() as u64)
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// 0.0 <= x < 1.0
    pub fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// lo..=hi
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        if hi <= lo {
            return lo;
        }
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
}

/// The Kwezt day of a moment: days start at 04:00 local time.
pub fn day_of(ms: i64) -> NaiveDate {
    Local.timestamp_millis_opt(ms).single().map(|t| (t.naive_local() - Duration::hours(4)).date()).unwrap_or_default()
}

fn local_time_of(ms: i64) -> Option<NaiveTime> {
    Local.timestamp_millis_opt(ms).single().map(|t| t.time())
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

// ------------------------------------------------------------------ levels

/// XP needed to reach `level` (level 1 = 0, 2 = 100, 3 = 250, 4 = 450, 5 = 700 ...).
pub fn level_floor(level: i64) -> i64 {
    let k = (level - 1).max(0);
    100 * k + 25 * k * (k - 1).max(0)
}

pub fn level_for(xp: i64) -> i64 {
    let mut l = 1;
    while level_floor(l + 1) <= xp {
        l += 1;
    }
    l
}

const TITLES: [(i64, &str); 10] = [
    (1, "Wanderer"),
    (3, "Apprentice"),
    (5, "Adventurer"),
    (8, "Pathfinder"),
    (12, "Knight"),
    (16, "Champion"),
    (20, "Hero"),
    (25, "Legend"),
    (30, "Mythic"),
    (40, "Ascended"),
];

pub fn level_title(level: i64) -> &'static str {
    TITLES.iter().rev().find(|(l, _)| level >= *l).map(|(_, t)| *t).unwrap_or("Wanderer")
}

/// Tier of the chest a new level drops.
fn level_chest_tier(level: i64) -> &'static str {
    if level % 10 == 0 {
        "legendary"
    } else if level % 5 == 0 {
        "epic"
    } else {
        "rare"
    }
}

// ------------------------------------------------------------------ chests and cards

pub const TIERS: [&str; 4] = ["common", "rare", "epic", "legendary"];
pub const CARD_KINDS: [&str; 4] = ["momentum", "double", "pardon", "coupon"];

pub fn card_info(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "momentum" => ("Momentum", "Your next 3 tasks give +50 % Favor."),
        "double" => ("Double up", "Your next task gives double Favor."),
        "pardon" => ("Pardon", "Forgives the Debt of your most recent miss (up to 100)."),
        "coupon" => ("Coupon", "One shop reward of up to 100 Favor for free. Use it when you buy."),
        _ => ("Card", ""),
    }
}

/// Chest tier for a finish worth `w` (W = Favor / 10). Bigger tasks roll better chests.
pub fn roll_tier(w: f64, rng: &mut Rng) -> &'static str {
    let w = w.clamp(0.5, 12.0);
    let leg = 0.004 * w;
    let epic = 0.03 * w;
    let rare = 0.15 + 0.03 * w;
    let r = rng.f();
    if r < leg {
        "legendary"
    } else if r < leg + epic {
        "epic"
    } else if r < leg + epic + rare {
        "rare"
    } else {
        "common"
    }
}

fn roll_card(rng: &mut Rng) -> String {
    let r = rng.f();
    let k = if r < 0.35 {
        "momentum"
    } else if r < 0.60 {
        "double"
    } else if r < 0.80 {
        "pardon"
    } else {
        "coupon"
    };
    k.to_string()
}

/// Contents of a chest of `tier` for a finish that paid `base` Favor: (favor, shards, cards).
pub fn roll_loot(tier: &str, base: i64, rng: &mut Rng) -> (i64, i64, Vec<String>) {
    let base = base.max(10) as f64;
    let (pct, min, shards, card) = match tier {
        "legendary" => (rng.range(100, 200), 40, rng.range(20, 40), 1.0),
        "epic" => (rng.range(60, 100), 15, rng.range(8, 15), 0.7),
        "rare" => (rng.range(30, 60), 5, rng.range(3, 6), 0.3),
        _ => (rng.range(20, 40), 3, rng.range(1, 3), 0.05),
    };
    let favor = ((base * pct as f64 / 100.0).round() as i64).max(min);
    let mut cards = Vec::new();
    if rng.f() < card {
        cards.push(roll_card(rng));
    }
    if tier == "legendary" && rng.f() < 0.5 {
        cards.push(roll_card(rng));
    }
    (favor, shards, cards)
}

fn chest_event(id: String, device: &str, at_ms: i64, tier: &str, source: String, base: i64, rng: &mut Rng) -> Event {
    let (favor, shards, cards) = roll_loot(tier, base, rng);
    Event::with_id(id, device, at_ms, EventKind::ChestRolled { tier: tier.to_string(), source, favor, shards, cards })
}

fn opened(events: &[Event]) -> HashSet<&str> {
    events.iter().filter_map(|e| if let EventKind::ChestOpened { chest } = &e.kind { Some(chest.as_str()) } else { None }).collect()
}

fn played(events: &[Event]) -> HashSet<&str> {
    events.iter().filter_map(|e| if let EventKind::CardPlayed { card, .. } = &e.kind { Some(card.as_str()) } else { None }).collect()
}

/// Cards in hand: from opened chests, not played yet. (card id, kind)
pub fn hand(events: &[Event]) -> Vec<(String, String)> {
    let open = opened(events);
    let used = played(events);
    let mut out = Vec::new();
    for e in events {
        if let EventKind::ChestRolled { cards, .. } = &e.kind {
            if !open.contains(e.id.as_str()) {
                continue;
            }
            for (i, k) in cards.iter().enumerate() {
                let id = format!("{}#{i}", e.id);
                if !used.contains(id.as_str()) {
                    out.push((id, k.clone()));
                }
            }
        }
    }
    out
}

/// Charges left of an active card effect (`momentum` = 3 per play, `double` = 1).
pub fn charges(events: &[Event], kind: &str) -> i64 {
    let per = if kind == "momentum" { 3 } else { 1 };
    let plays = events.iter().filter(|e| matches!(&e.kind, EventKind::CardPlayed { kind: k, .. } if k == kind)).count() as i64;
    let used = events.iter().filter(|e| matches!(&e.kind, EventKind::TaskDone { buffs, .. } if buffs.iter().any(|b| b == kind))).count() as i64;
    (plays * per - used).max(0)
}

// ------------------------------------------------------------------ buffs

#[derive(Debug, Clone, PartialEq)]
pub struct Buff {
    pub key: String,
    pub name: String,
    pub pct: i64,
    pub tip: String,
}

impl Buff {
    fn new(key: impl Into<String>, name: impl Into<String>, pct: i64, tip: impl Into<String>) -> Self {
        Buff { key: key.into(), name: name.into(), pct, tip: tip.into() }
    }
    pub fn json(&self) -> Value {
        json!({"key": self.key, "name": self.name, "pct": self.pct, "tip": self.tip})
    }
}

/// Today's Bounty: one open task per day pays +50 %. Picked the same way on every device
/// (from the day and the task ids), most urgent tasks first. None once today's was claimed.
pub fn bounty(list: &[Task], events: &[Event], today: NaiveDate) -> Option<String> {
    let claimed = events
        .iter()
        .any(|e| matches!(&e.kind, EventKind::TaskDone { buffs, .. } if buffs.iter().any(|b| b == "bounty")) && day_of(e.at_ms) == today);
    if claimed {
        return None;
    }
    let focus = items::focus(list, today);
    let tasks: HashMap<&str, &Task> = list.iter().map(|t| (t.id.as_str(), t)).collect();
    let pool: Vec<&items::FocusEntry> = focus.iter().filter(|f| tasks.get(f.task_id.as_str()).is_some_and(|t| !t.habit)).collect();
    let best = pool.first()?.urgency;
    let key = today.to_string();
    pool.iter().filter(|f| f.urgency == best).min_by_key(|f| fnv(&format!("{key}:{}", f.task_id))).map(|f| f.task_id.clone())
}

/// TaskDone events in the combo window before `now_ms`. Extra reps of a habit done several
/// times a day (ids with "#") don't count, so water glasses don't pump up the combo.
pub fn combo_count(events: &[Event], now_ms: i64) -> i64 {
    events.iter().filter(|e| matches!(e.kind, EventKind::TaskDone { favor, .. } if favor > 0) && !e.id.contains('#') && !e.id.starts_with("kw:urge:") && !e.id.starts_with("kw:bad:") && e.at_ms > now_ms - COMBO_WINDOW_MS && e.at_ms <= now_ms).count() as i64
}

/// Buffs a finish of `task` right now would get. `bounty_id` from [`bounty`].
pub fn buffs_for(task: &Task, bounty_id: Option<&str>, events: &[Event], now_ms: i64, today: NaiveDate) -> Vec<Buff> {
    let mut out = Vec::new();
    if task.missed.keys().any(|k| !task.done.contains_key(k)) {
        return out; // late: half pay, no bonuses
    }
    if bounty_id == Some(task.id.as_str()) {
        out.push(Buff::new("bounty", "Bounty", 50, "Today's bounty: this task pays +50 %."));
    }
    let n = combo_count(events, now_ms);
    if n >= 1 {
        let step = n + 1;
        out.push(Buff::new(format!("combo:{step}"), format!("Combo x{step}"), (10 * n).min(50), "Tasks finished within 2 hours of each other: +10 % per step, up to +50 %."));
    }
    let early = match task.current(today) {
        Some((_, d)) if task.due_day.is_some() && d > today => true,
        Some((_, d)) if d == today => match (task.due_time, local_time_of(now_ms)) {
            (Some(due), Some(now)) => now < due && now.hour() >= 4,
            _ => false,
        },
        _ => false,
    };
    if early {
        out.push(Buff::new("early", "Early", 10, "Finished before its day or time: +10 %."));
    }
    let focused = events.iter().any(|e| match &e.kind {
        EventKind::TimeLogged { item: Some(i), kind, start_ms, .. } => i == &task.id && kind != "break" && day_of(*start_ms) == today,
        _ => false,
    });
    if focused {
        out.push(Buff::new("focused", "Focused", 20, "You ran a focus session on this task today: +20 %."));
    }
    if charges(events, "momentum") > 0 {
        out.push(Buff::new("momentum", "Momentum", 50, "Momentum card: +50 % for 3 tasks."));
    }
    if charges(events, "double") > 0 {
        out.push(Buff::new("double", "Double up", 100, "Double up card: double Favor."));
    }
    out
}

// ------------------------------------------------------------------ finishing with rewards

/// Finishes `task` like [`items::finish`], then adds buffs, a chest and level-up chests.
/// Returns the events to append and a summary for the celebration.
#[allow(clippy::too_many_arguments)]
pub fn finish(task: &Task, list: &[Task], events: &[Event], device: &str, now_ms: i64, today: NaiveDate, tables: &Tables, rng: &mut Rng) -> Result<(Vec<Event>, Value), String> {
    let late = task.missed.keys().any(|k| !task.done.contains_key(k));
    let streak_bonus = if late { 1.0 } else { items::streak_bonus(task, today) };
    let bounty_id = bounty(list, events, today);
    let buffs = buffs_for(task, bounty_id.as_deref(), events, now_ms, today);
    let mut out = items::finish(task, device, now_ms, today, tables)?;
    // Habits done several times a day: which rep this is, and whether it completes the day.
    let key = out[0].id.rsplit(':').next().unwrap_or("").split('#').next().unwrap_or("").to_string();
    let rep = task.reps_of(&key) + 1;
    let completes_day = rep >= task.needed();
    let streak = if task.habit { task.streak(today).0 + u32::from(completes_day) } else { 0 };
    let mut favor = 0;
    let mut base = 0;
    let mut cleared = 0;
    let mut done_id = String::new();
    let pct: i64 = buffs.iter().map(|b| b.pct).sum();
    for e in out.iter_mut() {
        match &mut e.kind {
            EventKind::TaskDone { favor: f, buffs: bs, .. } => {
                base = *f;
                *f = ((*f as f64) * (1.0 + pct as f64 / 100.0)).round() as i64;
                bs.extend(buffs.iter().map(|b| b.key.clone()));
                favor = *f;
                done_id = e.id.clone();
            }
            EventKind::DebtCleared { amount, .. } => cleared = *amount,
            _ => {}
        }
    }
    let mut chest = Value::Null;
    // One chest per finished occurrence: only the rep that completes the day drops it.
    if favor > 0 && completes_day {
        let w = base as f64 / 10.0;
        let tier = roll_tier(w, rng);
        let ev = chest_event(format!("chest:{done_id}"), device, now_ms, tier, done_id.clone(), favor, rng);
        chest = json!({"id": ev.id, "tier": tier});
        out.push(ev);
    }
    let xp_before = balance(events).xp;
    let lv_before = level_for(xp_before);
    let lv_after = level_for(xp_before + favor);
    let mut level_chests = Vec::new();
    for l in (lv_before + 1)..=lv_after {
        let ev = chest_event(format!("chest:level:{l}"), device, now_ms, level_chest_tier(l), format!("level:{l}"), 100 + 20 * l, rng);
        level_chests.push(json!({"id": ev.id, "tier": level_chest_tier(l), "level": l}));
        out.push(ev);
    }
    let xp = xp_before + favor;
    let summary = json!({
        "title": task.title,
        "favor": favor,
        "base": base,
        "buffs": buffs.iter().map(Buff::json).collect::<Vec<_>>(),
        "late": late,
        "debt_cleared": cleared,
        "habit": task.habit,
        "streak": streak,
        "bonus_pct": ((streak_bonus - 1.0) * 100.0).round() as i64,
        "chest": chest,
        "rep": rep,
        "per_day": task.needed(),
        "level_chests": level_chests,
        "level_before": lv_before,
        "level": lv_after,
        "level_title": level_title(lv_after),
        "xp": xp,
        "floor": level_floor(lv_after),
        "next": level_floor(lv_after + 1),
    });
    Ok((out, summary))
}

/// Chests owed for progress made without a finish in this version: levels reached (also
/// earlier, so updating gives a welcome chest per level) and a clean last week (at least 5
/// tasks done and nothing missed). Fixed ids, so two devices never pay one twice.
pub fn catch_up(events: &[Event], device: &str, now_ms: i64, today: NaiveDate, rng: &mut Rng) -> Vec<Event> {
    let have: HashSet<&str> = events.iter().map(|e| e.id.as_str()).collect();
    let mut out = Vec::new();
    let lv = level_for(balance(events).xp);
    for l in 2..=lv {
        let id = format!("chest:level:{l}");
        if !have.contains(id.as_str()) {
            out.push(chest_event(id, device, now_ms, level_chest_tier(l), format!("level:{l}"), 100 + 20 * l, rng));
        }
    }
    let monday = today - Duration::days(today.weekday().num_days_from_monday() as i64) - Duration::days(7);
    let id = format!("chest:week:{monday}");
    if !have.contains(id.as_str()) {
        let in_week = |e: &&Event| {
            let d = day_of(e.at_ms);
            d >= monday && d < monday + Duration::days(7)
        };
        let done = events.iter().filter(in_week).filter(|e| matches!(e.kind, EventKind::TaskDone { .. })).count();
        let missed = events.iter().filter(in_week).filter(|e| matches!(e.kind, EventKind::TaskMissed { debt, .. } if debt > 0)).count();
        if done >= 5 && missed == 0 {
            out.push(chest_event(id, device, now_ms, "epic", format!("week:{monday}"), 150, rng));
        }
    }
    out
}

// ------------------------------------------------------------------ shop

#[derive(Debug, Clone)]
pub struct ShopItem {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub cost: i64,
    pub minutes: i64,
    pub note: String,
}

impl ShopItem {
    fn json(&self) -> Value {
        json!({"id": self.id, "name": self.name, "kind": self.kind, "cost": self.cost, "minutes": self.minutes, "note": self.note})
    }
    fn from(v: &Value) -> Option<ShopItem> {
        Some(ShopItem {
            id: v.get("id")?.as_str()?.to_string(),
            name: v.get("name")?.as_str()?.to_string(),
            kind: v.get("kind").and_then(Value::as_str).unwrap_or("real").to_string(),
            cost: v.get("cost")?.as_i64()?.max(0),
            minutes: v.get("minutes").and_then(Value::as_i64).unwrap_or(0).max(0),
            note: v.get("note").and_then(Value::as_str).unwrap_or("").to_string(),
        })
    }
}

/// Starter rewards shown until you change the shop (edit or delete them freely).
pub fn default_shop() -> Vec<ShopItem> {
    let it = |id: &str, name: &str, kind: &str, cost: i64, minutes: i64, note: &str| ShopItem { id: id.into(), name: name.into(), kind: kind.into(), cost, minutes, note: note.into() };
    vec![
        it("treat", "A fancy coffee or snack", "real", 120, 0, "Buy it, then enjoy it for real and tap Enjoyed."),
        it("episode", "Watch an episode", "real", 80, 0, "One episode of a show, guilt-free."),
        it("sleepin", "Sleep in one morning", "real", 250, 0, ""),
        it("takeout", "Order takeout", "real", 400, 0, ""),
        it("wishlist", "Buy something small you wanted", "real", 700, 0, ""),
        it("play30", "30 minutes of game time", "playtime", 60, 30, "Adds to your playtime for gated games."),
        it("play120", "2 hours of game time", "playtime", 200, 120, "Adds to your playtime for gated games."),
        it("ingame", "A gift in your game", "game", 100, 0, "Claim it in a game with a Kwezt hook, or give yourself something in-game and tap Claimed."),
    ]
}

pub fn shop_items(settings: &BTreeMap<String, Value>) -> Vec<ShopItem> {
    let mut items = match settings.get("shop").and_then(|v| v.get("items")).and_then(Value::as_array) {
        Some(list) => list.iter().filter_map(ShopItem::from).collect(),
        None => default_shop(),
    };
    // Game boons from the desktop helper's boon packs (`game_boons`, kept up to date by
    // kwezt-games): bought anywhere, applied in the game on the computer.
    if let Some(list) = settings.get("game_boons").and_then(Value::as_array) {
        items.extend(list.iter().filter_map(ShopItem::from).filter(|i| i.id.starts_with("boon:")).map(|mut i| {
            i.kind = "game".into();
            i
        }));
    }
    items
}

/// Built-in cosmetics, bought with Shards: (id, slot, name, shards, level needed, note).
pub const COSMETICS: [(&str, &str, &str, i64, i64, &str); 16] = [
    ("effect:confetti", "effect", "Confetti", 0, 1, "Classic confetti burst."),
    ("effect:fireworks", "effect", "Fireworks", 30, 2, "Rockets that pop in your colours."),
    ("effect:hearts", "effect", "Hearts", 40, 3, "A shower of hearts."),
    ("effect:goldrain", "effect", "Gold rain", 60, 4, "Coins rain down the screen."),
    ("effect:stars", "effect", "Starfall", 90, 6, "Shooting stars across the screen."),
    ("sound:chime", "sound", "Chime", 0, 1, "A bright little chime."),
    ("sound:coins", "sound", "Coins", 25, 2, "The clink of coins."),
    ("sound:fanfare", "sound", "Fanfare", 70, 5, "A short heroic fanfare."),
    ("sound:off", "sound", "Silent", 0, 1, "No sound."),
    ("title:diligent", "title", "the Diligent", 20, 1, "A title shown with your level."),
    ("title:taskslayer", "title", "Taskslayer", 50, 3, "A title shown with your level."),
    ("title:dragon", "title", "Dragon of Deadlines", 120, 8, "A title shown with your level."),
    ("title:unstoppable", "title", "the Unstoppable", 200, 12, "A title shown with your level."),
    ("frame:silver", "frame", "Silver frame", 40, 3, "A silver ring around your level badge."),
    ("frame:gold", "frame", "Gold frame", 100, 7, "A gold ring around your level badge."),
    ("frame:aurora", "frame", "Aurora frame", 250, 15, "A shimmering ring around your level badge."),
];

pub fn cosmetic(id: &str) -> Option<(&'static str, &'static str, &'static str, i64, i64, &'static str)> {
    COSMETICS.iter().find(|c| c.0 == id).copied()
}

pub fn equipped(settings: &BTreeMap<String, Value>) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("effect".into(), "effect:confetti".into());
    m.insert("sound".into(), "sound:chime".into());
    m.insert("title".into(), Value::Null);
    m.insert("frame".into(), Value::Null);
    if let Some(Value::Object(o)) = settings.get("equipped") {
        for (k, v) in o {
            m.insert(k.clone(), v.clone());
        }
    }
    m
}

pub fn owned_cosmetics(events: &[Event]) -> HashSet<String> {
    let mut s: HashSet<String> = COSMETICS.iter().filter(|c| c.3 == 0).map(|c| c.0.to_string()).collect();
    for e in events {
        if let EventKind::ItemBought { item, kind, .. } = &e.kind {
            if kind == "digital" {
                s.insert(item.clone());
            }
        }
    }
    s
}

pub fn price(item: &ShopItem, debt: i64) -> i64 {
    if debt >= PRICE_TIER_DEBT {
        (item.cost as f64 * 1.25).round() as i64
    } else {
        item.cost
    }
}

/// A reward you bought, with what happened to it since.
#[derive(Debug, Clone)]
pub struct Owned {
    pub id: String,
    pub item: String,
    pub name: String,
    pub kind: String,
    pub cost: i64,
    pub at_ms: i64,
    pub redeemed: bool,
    pub hold: Option<Hold>,
}

#[derive(Debug, Clone)]
pub struct Hold {
    pub since_ms: i64,
    pub until_ms: i64,
    pub state: &'static str,
    pub task: String,
    source: Option<String>,
}

pub fn ransom_of(cost: i64) -> i64 {
    (cost / 2).max(10)
}

/// Real-life and in-game rewards you bought (not playtime or cosmetics), oldest first, with
/// the Collector's holds worked out from the ledger.
pub fn inventory(events: &[Event], now_ms: i64) -> Vec<Owned> {
    let mut owned: Vec<Owned> = Vec::new();
    for e in events {
        match &e.kind {
            EventKind::ItemBought { item, name, kind, cost, .. } if kind == "real" || kind == "game" => owned.push(Owned {
                id: e.id.clone(),
                item: item.clone(),
                name: name.clone(),
                kind: kind.clone(),
                cost: *cost,
                at_ms: e.at_ms,
                redeemed: false,
                hold: None,
            }),
            EventKind::ItemRedeemed { bought } => {
                if let Some(o) = owned.iter_mut().find(|o| &o.id == bought) {
                    if o.hold.as_ref().is_none_or(|h| h.state == "returned") {
                        o.redeemed = true;
                    }
                }
            }
            EventKind::TaskMissed { debt, title, source, .. } if *debt > 0 => {
                expire(&mut owned, e.at_ms);
                let target = owned.iter_mut().rev().find(|o| !o.redeemed && o.at_ms <= e.at_ms && o.hold.as_ref().is_none_or(|h| h.state == "returned"));
                if let Some(o) = target {
                    o.hold = Some(Hold { since_ms: e.at_ms, until_ms: e.at_ms + HOLD_MS, state: "held", task: title.clone(), source: source.clone() });
                }
            }
            EventKind::TaskDone { source: Some(s), .. } => {
                expire(&mut owned, e.at_ms);
                for o in owned.iter_mut() {
                    if let Some(h) = o.hold.as_mut() {
                        if h.state == "held" && h.source.as_deref() == Some(s.as_str()) && e.at_ms >= h.since_ms {
                            h.state = "returned";
                        }
                    }
                }
            }
            EventKind::RansomPaid { bought, .. } => {
                expire(&mut owned, e.at_ms);
                if let Some(h) = owned.iter_mut().find(|o| &o.id == bought).and_then(|o| o.hold.as_mut()) {
                    if h.state == "held" {
                        h.state = "returned";
                    }
                }
            }
            _ => {}
        }
    }
    expire(&mut owned, now_ms);
    owned
}

fn expire(owned: &mut [Owned], at: i64) {
    for o in owned.iter_mut() {
        if let Some(h) = o.hold.as_mut() {
            if h.state == "held" && at >= h.until_ms {
                h.state = "destroyed";
            }
        }
    }
}

fn owned_json(o: &Owned) -> Value {
    let state = match &o.hold {
        Some(h) if h.state == "held" => "held",
        Some(h) if h.state == "destroyed" => "destroyed",
        _ if o.redeemed => "redeemed",
        _ => "ready",
    };
    json!({
        "id": o.id, "item": o.item, "name": o.name, "kind": o.kind, "cost": o.cost, "at_ms": o.at_ms, "state": state,
        "hold_until_ms": o.hold.as_ref().map(|h| h.until_ms),
        "hold_task": o.hold.as_ref().map(|h| h.task.clone()),
        "ransom": ransom_of(o.cost),
    })
}

// ------------------------------------------------------------------ badges

pub struct BadgeDef {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub tiers: [i64; 3],
}

pub const BADGES: [BadgeDef; 17] = [
    BadgeDef { id: "quests", name: "Quester", desc: "Tasks finished", tiers: [10, 100, 1000] },
    BadgeDef { id: "habits", name: "Creature of habit", desc: "Habit check-ins", tiers: [10, 100, 500] },
    BadgeDef { id: "streak", name: "On fire", desc: "Best habit streak (days)", tiers: [7, 30, 100] },
    BadgeDef { id: "level", name: "Rising", desc: "Level reached", tiers: [5, 10, 20] },
    BadgeDef { id: "focus", name: "Deep focus", desc: "Focus sessions", tiers: [10, 50, 200] },
    BadgeDef { id: "chests", name: "Treasure hunter", desc: "Chests opened", tiers: [10, 50, 250] },
    BadgeDef { id: "lucky", name: "Lucky", desc: "Legendary chests opened", tiers: [1, 3, 10] },
    BadgeDef { id: "epic", name: "Epic deeds", desc: "Epic tasks finished", tiers: [1, 10, 50] },
    BadgeDef { id: "early", name: "Early bird", desc: "Tasks finished early", tiers: [10, 50, 200] },
    BadgeDef { id: "bounty", name: "Bounty hunter", desc: "Bounties claimed", tiers: [5, 25, 100] },
    BadgeDef { id: "combo", name: "Combo master", desc: "Longest combo", tiers: [3, 5, 8] },
    BadgeDef { id: "treats", name: "Treat yourself", desc: "Rewards enjoyed", tiers: [1, 10, 50] },
    BadgeDef { id: "clean", name: "Clean slate", desc: "Days in a row without Debt", tiers: [3, 7, 30] },
    BadgeDef { id: "cards", name: "Card sharp", desc: "Boon cards played", tiers: [1, 10, 50] },
    BadgeDef { id: "night", name: "Night owl", desc: "Tasks finished after 22:00", tiers: [5, 25, 100] },
    BadgeDef { id: "free", name: "Breaking free", desc: "Clean days in a row (bad habit)", tiers: [7, 30, 90] },
    BadgeDef { id: "urges", name: "Urge surfer", desc: "Urges resisted", tiers: [10, 50, 200] },
];

/// The value behind each badge, from the whole history.
pub fn badge_values(events: &[Event], list: &[Task], today: NaiveDate) -> BTreeMap<&'static str, i64> {
    let mut v: BTreeMap<&'static str, i64> = BADGES.iter().map(|b| (b.id, 0)).collect();
    let habit_sources: HashSet<String> = list.iter().filter(|t| t.habit).map(|t| format!("{SOURCE_PREFIX}{}", t.id)).collect();
    let tiers: HashMap<&str, &str> = events.iter().filter_map(|e| if let EventKind::ChestRolled { tier, .. } = &e.kind { Some((e.id.as_str(), tier.as_str())) } else { None }).collect();
    let mut debt: i64 = 0;
    let mut debt_days: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    for e in events {
        match &e.kind {
            EventKind::TaskDone { grade, .. } if grade != "achievement" && e.id.starts_with("kw:urge:") => *v.get_mut("urges").unwrap() += 1,
            EventKind::TaskDone { grade, source, buffs, favor, .. } if grade != "achievement" => {
                *v.get_mut("quests").unwrap() += 1;
                if source.as_ref().is_some_and(|s| habit_sources.contains(s)) {
                    *v.get_mut("habits").unwrap() += 1;
                }
                if grade == "epic" {
                    *v.get_mut("epic").unwrap() += 1;
                }
                for b in buffs {
                    match b.as_str() {
                        "early" => *v.get_mut("early").unwrap() += 1,
                        "bounty" => *v.get_mut("bounty").unwrap() += 1,
                        c if c.starts_with("combo:") => {
                            let n: i64 = c[6..].parse().unwrap_or(0);
                            let m = v.get_mut("combo").unwrap();
                            *m = (*m).max(n);
                        }
                        _ => {}
                    }
                }
                if *favor > 0 {
                    if let Some(t) = local_time_of(e.at_ms) {
                        if t.hour() >= 22 || t.hour() < 4 {
                            *v.get_mut("night").unwrap() += 1;
                        }
                    }
                }
            }
            EventKind::TaskMissed { debt: d, .. } => debt += d,
            EventKind::DebtAdded { amount, .. } => debt += amount,
            EventKind::DebtCleared { amount, .. } => debt = (debt - amount).max(0),
            EventKind::TimeLogged { kind, .. } if kind == "focus" => *v.get_mut("focus").unwrap() += 1,
            EventKind::ChestOpened { chest } => {
                if tiers.contains_key(chest.as_str()) {
                    *v.get_mut("chests").unwrap() += 1;
                    if tiers.get(chest.as_str()) == Some(&"legendary") {
                        *v.get_mut("lucky").unwrap() += 1;
                    }
                }
            }
            EventKind::ItemRedeemed { .. } => *v.get_mut("treats").unwrap() += 1,
            EventKind::CardPlayed { .. } => *v.get_mut("cards").unwrap() += 1,
            _ => {}
        }
        debt_days.insert(day_of(e.at_ms), debt.max(0));
    }
    // Clean slate: longest run of days that ended with no Debt, from the first event to today.
    if let Some((&first, _)) = debt_days.iter().next() {
        let (mut d, mut cur, mut last, mut best) = (first, 0i64, 0i64, 0i64);
        while d <= today {
            if let Some(x) = debt_days.get(&d) {
                last = *x;
            }
            cur = if last == 0 { cur + 1 } else { 0 };
            best = best.max(cur);
            d += Duration::days(1);
        }
        v.insert("clean", best);
    }
    let best_streak = list.iter().filter(|t| t.habit && !t.deleted).map(|t| t.streak(today).1 as i64).max().unwrap_or(0);
    v.insert("streak", best_streak);
    v.insert("level", level_for(balance(events).xp));
    let tables = Tables::default();
    let free = crate::bad::habits(events).iter().map(|h| crate::bad::status(h, events, today, &tables).best * if h.period == "week" { 7 } else { 1 }).max().unwrap_or(0);
    v.insert("free", free);
    v
}

pub fn badges_json(events: &[Event], list: &[Task], today: NaiveDate) -> Vec<Value> {
    let vals = badge_values(events, list, today);
    BADGES
        .iter()
        .map(|b| {
            let value = vals.get(b.id).copied().unwrap_or(0);
            let tier = b.tiers.iter().filter(|t| value >= **t).count();
            json!({
                "id": b.id, "name": b.name, "desc": b.desc, "value": value, "tier": tier,
                "tiers": b.tiers, "next": b.tiers.get(tier).copied(),
            })
        })
        .collect()
}

// ------------------------------------------------------------------ progress stats

fn grade_letter(done: i64, missed: i64) -> &'static str {
    if done + missed == 0 {
        return "-";
    }
    let r = done as f64 / (done + missed) as f64;
    if r >= 0.95 && done >= 5 {
        "S"
    } else if r >= 0.85 {
        "A"
    } else if r >= 0.7 {
        "B"
    } else if r >= 0.5 {
        "C"
    } else {
        "D"
    }
}

/// Heatmap, weekly bars, streaks, totals, this week's recap and per-habit grids.
pub fn stats(events: &[Event], list: &[Task], today: NaiveDate, weeks: i64) -> Value {
    let weeks = weeks.clamp(4, 53);
    let this_monday = today - Duration::days(today.weekday().num_days_from_monday() as i64);
    let start = this_monday - Duration::weeks(weeks - 1);
    let n = (today - start).num_days() + 1;
    let mut done = vec![0i64; n as usize];
    let mut favor = vec![0i64; n as usize];
    let mut missed = vec![0i64; n as usize];
    let mut wk_favor = vec![0i64; 12];
    let mut wk_debt = vec![0i64; 12];
    let mut wk_done = vec![0i64; 12];
    let wk_start = this_monday - Duration::weeks(11);
    let open = opened(events);
    let mut active: HashSet<NaiveDate> = HashSet::new();
    let (mut total_done, mut total_missed, mut focus_min) = (0i64, 0i64, 0i64);
    let mut per_day_all: HashMap<NaiveDate, i64> = HashMap::new();
    for e in events {
        let d = day_of(e.at_ms);
        let i = (d - start).num_days();
        let w = (d - wk_start).num_days().div_euclid(7);
        let in_range = i >= 0 && i < n;
        let in_wk = (0..12).contains(&w);
        match &e.kind {
            EventKind::TaskDone { favor: f, grade, .. } if grade != "achievement" => {
                total_done += 1;
                active.insert(d);
                *per_day_all.entry(d).or_default() += 1;
                if in_range {
                    done[i as usize] += 1;
                    favor[i as usize] += f;
                }
                if in_wk {
                    wk_favor[w as usize] += f;
                    wk_done[w as usize] += 1;
                }
            }
            EventKind::ChestRolled { favor: f, .. } if open.contains(e.id.as_str()) => {
                if in_wk {
                    wk_favor[w as usize] += f;
                }
            }
            EventKind::TaskMissed { debt, .. } => {
                total_missed += 1;
                if in_range {
                    missed[i as usize] += 1;
                }
                if in_wk {
                    wk_debt[w as usize] += debt;
                }
            }
            EventKind::DebtAdded { amount, .. } if in_wk => wk_debt[w as usize] += amount,
            EventKind::TimeLogged { minutes, kind, .. } if kind != "break" => focus_min += minutes,
            _ => {}
        }
    }
    // Days in a row with at least one task done (today may still be open).
    let mut d = if active.contains(&today) { today } else { today - Duration::days(1) };
    let mut streak = 0;
    while active.contains(&d) {
        streak += 1;
        d -= Duration::days(1);
    }
    let mut best = 0;
    let mut run = 0;
    let mut days: Vec<&NaiveDate> = active.iter().collect();
    days.sort();
    let mut prev: Option<NaiveDate> = None;
    for d in days {
        run = if prev.is_some_and(|p| *d - p == Duration::days(1)) { run + 1 } else { 1 };
        best = best.max(run);
        prev = Some(*d);
    }
    let wi = 11usize;
    let habits: Vec<Value> = list
        .iter()
        .filter(|t| t.habit && !t.deleted)
        .map(|t| {
            let from = today - Duration::days(83);
            let mut grid = vec![0i64; 84];
            for at in t.done.values() {
                let i = (day_of(*at) - from).num_days();
                if (0..84).contains(&i) {
                    grid[i as usize] += 1;
                }
            }
            let (cur, best) = t.streak(today);
            json!({"id": t.id, "title": t.title, "from": from.to_string(), "days": grid, "streak": cur, "best": best,
                   "rate": (grid.iter().filter(|x| **x > 0).count() as f64 / 84.0 * 100.0).round() as i64})
        })
        .collect();
    json!({
        "start": start.to_string(),
        "today": today.to_string(),
        "done": done,
        "favor": favor,
        "missed": missed,
        "weeks": {"start": wk_start.to_string(), "favor": wk_favor, "debt": wk_debt, "done": wk_done},
        "streak": streak,
        "best_streak": best,
        "best_day": per_day_all.values().copied().max().unwrap_or(0),
        "total_done": total_done,
        "total_missed": total_missed,
        "focus_minutes": focus_min,
        "week": {
            "done": wk_done[wi], "favor": wk_favor[wi], "debt": wk_debt[wi],
            "missed": missed.iter().rev().take(today.weekday().num_days_from_monday() as usize + 1).sum::<i64>(),
            "grade": grade_letter(wk_done[wi], missed.iter().rev().take(today.weekday().num_days_from_monday() as usize + 1).sum::<i64>()),
        },
        "habits": habits,
    })
}

// ------------------------------------------------------------------ command interface

/// What a rewards command needs to know.
pub struct Ctx<'a> {
    pub events: &'a [Event],
    pub list: &'a [Task],
    pub device: &'a str,
    pub now_ms: i64,
    pub today: NaiveDate,
}

fn s<'a>(v: &'a Value, k: &str) -> Result<&'a str, String> {
    v.get(k).and_then(Value::as_str).ok_or_else(|| format!("missing {k}"))
}

/// JSON commands for the app: summary, shop, buy, redeem, ransom, open, play, equip,
/// save_shop, badges, stats, buffs, catch_up. Returns (reply, events to append).
pub fn api(cmd: &str, arg: &Value, c: &Ctx, rng: &mut Rng) -> Result<(Value, Vec<Event>), String> {
    let settings = views::settings(c.events);
    let b = balance(c.events);
    match cmd {
        "summary" => Ok((summary(c, &settings), vec![])),
        "catch_up" => {
            let ev = catch_up(c.events, c.device, c.now_ms, c.today, rng);
            Ok((json!({"added": ev.len()}), ev))
        }
        "shop" => {
            let items: Vec<Value> = shop_items(&settings)
                .iter()
                .map(|i| {
                    let mut v = i.json();
                    v["price"] = price(i, b.debt).into();
                    v
                })
                .collect();
            let owned = owned_cosmetics(c.events);
            let level = level_for(b.xp);
            let cos: Vec<Value> = COSMETICS
                .iter()
                .map(|x| json!({"id": x.0, "slot": x.1, "name": x.2, "price": x.3, "level": x.4, "note": x.5, "owned": owned.contains(x.0), "locked": level < x.4}))
                .collect();
            let inv: Vec<Value> = inventory(c.events, c.now_ms).iter().rev().map(owned_json).collect();
            Ok((json!({"items": items, "cosmetics": cos, "inventory": inv, "equipped": equipped(&settings), "price_up": b.debt >= PRICE_TIER_DEBT, "favor": b.favor, "shards": b.shards, "level": level}), vec![]))
        }
        "save_shop" => {
            let items = arg.get("items").and_then(Value::as_array).ok_or("missing items")?;
            // Game boons come from the boon packs on the computer, so they are never saved here.
            let clean: Vec<Value> = items.iter().filter_map(ShopItem::from).filter(|i| !i.id.starts_with("boon:")).map(|i| i.json()).collect();
            Ok((json!({"saved": clean.len()}), vec![views::setting_event(c.device, "shop", json!({"items": clean}))]))
        }
        "buy" => buy(c, &settings, arg),
        "redeem" => {
            let id = s(arg, "bought")?;
            let inv = inventory(c.events, c.now_ms);
            let o = inv.iter().find(|o| o.id == id).ok_or("not in your rewards")?;
            if o.redeemed {
                return Err("already enjoyed".into());
            }
            if o.hold.as_ref().is_some_and(|h| h.state != "returned") {
                return Err("the Collector has it; get it back first".into());
            }
            Ok((json!({"name": o.name}), vec![Event::with_id(format!("redeem:{id}"), c.device, c.now_ms, EventKind::ItemRedeemed { bought: id.to_string() })]))
        }
        "ransom" => {
            let id = s(arg, "bought")?;
            let inv = inventory(c.events, c.now_ms);
            let o = inv.iter().find(|o| o.id == id).ok_or("not in your rewards")?;
            if !o.hold.as_ref().is_some_and(|h| h.state == "held") {
                return Err("the Collector is not holding this".into());
            }
            let amount = ransom_of(o.cost);
            if b.favor < amount {
                return Err(format!("the ransom is {amount} Favor; you have {}", b.favor));
            }
            Ok((json!({"name": o.name, "amount": amount}), vec![Event::new(c.device, EventKind::RansomPaid { bought: id.to_string(), amount })]))
        }
        "open" => {
            let ids: Vec<String> = match arg.get("chest").and_then(Value::as_str) {
                Some(id) => vec![id.to_string()],
                None => unopened(c.events).iter().map(|e| e.id.clone()).collect(),
            };
            let open = opened(c.events);
            let mut loot = Vec::new();
            let mut out = Vec::new();
            let (mut fav, mut sh) = (0, 0);
            for id in ids {
                let e = c.events.iter().find(|e| e.id == id).ok_or("no such chest")?;
                let EventKind::ChestRolled { tier, favor, shards, cards, source } = &e.kind else { return Err("not a chest".into()) };
                if open.contains(id.as_str()) {
                    continue;
                }
                fav += favor;
                sh += shards;
                loot.push(json!({"id": id, "tier": tier, "favor": favor, "shards": shards, "source": source_text(c.events, source),
                                 "cards": cards.iter().map(|k| { let (n, d) = card_info(k); json!({"kind": k, "name": n, "desc": d}) }).collect::<Vec<_>>()}));
                out.push(Event::with_id(format!("open:{id}"), c.device, c.now_ms, EventKind::ChestOpened { chest: id.clone() }));
            }
            let lv_before = level_for(b.xp);
            let lv_after = level_for(b.xp + fav);
            let mut all = c.events.to_vec();
            all.extend(out.iter().cloned());
            // Chest Favor is XP too, so opening can level you up (which drops the next chest).
            let more = catch_up(&all, c.device, c.now_ms, c.today, rng);
            out.extend(more);
            Ok((json!({"chests": loot, "favor": fav, "shards": sh, "level_before": lv_before, "level": lv_after, "level_title": level_title(lv_after)}), out))
        }
        "play" => {
            let card = s(arg, "card")?;
            let (_, kind) = hand(c.events).into_iter().find(|(id, _)| id == card).ok_or("that card is not in your hand")?;
            let mut out = vec![Event::with_id(format!("play:{card}"), c.device, c.now_ms, EventKind::CardPlayed { card: card.to_string(), kind: kind.clone() })];
            let mut msg = card_info(&kind).1.to_string();
            match kind.as_str() {
                "pardon" => {
                    if b.debt <= 0 {
                        return Err("you have no Debt to forgive; keep the card for later".into());
                    }
                    let last = c.events.iter().rev().find_map(|e| if let EventKind::TaskMissed { debt, title, .. } = &e.kind { (*debt > 0).then(|| (*debt, title.clone())) } else { None });
                    let (d, title) = last.unwrap_or((b.debt, "Debt".into()));
                    let amount = d.min(100).min(b.debt);
                    out.push(Event::new(c.device, EventKind::DebtCleared { amount, reason: format!("Pardon card: {title}") }));
                    msg = format!("Pardon: {amount} Debt forgiven ({title}).");
                }
                "coupon" => return Err("use a coupon when you buy something in the shop".into()),
                _ => {}
            }
            Ok((json!({"kind": kind, "message": msg}), out))
        }
        "equip" => {
            let slot = s(arg, "slot")?;
            let id = arg.get("id").and_then(Value::as_str);
            if let Some(id) = id {
                let cos = cosmetic(id).ok_or("unknown cosmetic")?;
                if cos.1 != slot {
                    return Err("wrong slot".into());
                }
                if !owned_cosmetics(c.events).contains(id) {
                    return Err("buy it first".into());
                }
            }
            let mut eq = match settings.get("equipped") {
                Some(Value::Object(o)) => o.clone(),
                _ => Map::new(),
            };
            eq.insert(slot.to_string(), id.map(Value::from).unwrap_or(Value::Null));
            Ok((json!({"equipped": eq}), vec![views::setting_event(c.device, "equipped", Value::Object(eq.clone()))]))
        }
        "badges" => Ok((json!({"badges": badges_json(c.events, c.list, c.today)}), vec![])),
        "stats" => Ok((stats(c.events, c.list, c.today, arg.get("weeks").and_then(Value::as_i64).unwrap_or(26)), vec![])),
        "buffs" => {
            let bid = bounty(c.list, c.events, c.today);
            let mut m = Map::new();
            for t in c.list.iter().filter(|t| !t.deleted && !t.is_finished()) {
                let bs = buffs_for(t, bid.as_deref(), c.events, c.now_ms, c.today);
                if !bs.is_empty() {
                    m.insert(t.id.clone(), bs.iter().map(Buff::json).collect::<Vec<_>>().into());
                }
            }
            Ok((json!({"buffs": m, "bounty": bid}), vec![]))
        }
        other => Err(format!("unknown rewards command {other}")),
    }
}

fn unopened(events: &[Event]) -> Vec<&Event> {
    let open = opened(events);
    events.iter().filter(|e| matches!(e.kind, EventKind::ChestRolled { .. }) && !open.contains(e.id.as_str())).collect()
}

fn source_text(events: &[Event], source: &str) -> String {
    if let Some(l) = source.strip_prefix("level:") {
        return format!("Level {l} reached");
    }
    if let Some(w) = source.strip_prefix("week:") {
        return format!("Clean week from {w}");
    }
    events
        .iter()
        .find(|e| e.id == source)
        .and_then(|e| if let EventKind::TaskDone { title, .. } = &e.kind { Some(title.clone()) } else { None })
        .unwrap_or_default()
}

fn summary(c: &Ctx, settings: &BTreeMap<String, Value>) -> Value {
    let b = balance(c.events);
    let level = level_for(b.xp);
    let eq = equipped(settings);
    let title = eq.get("title").and_then(Value::as_str).and_then(cosmetic).map(|x| x.2.to_string());
    let chests: Vec<Value> = unopened(c.events)
        .iter()
        .map(|e| {
            let (tier, source) = match &e.kind {
                EventKind::ChestRolled { tier, source, .. } => (tier.clone(), source.clone()),
                _ => unreachable!(),
            };
            json!({"id": e.id, "tier": tier, "source": source_text(c.events, &source)})
        })
        .collect();
    let hand: Vec<Value> = hand(c.events)
        .into_iter()
        .map(|(id, k)| {
            let (n, d) = card_info(&k);
            json!({"id": id, "kind": k, "name": n, "desc": d})
        })
        .collect();
    let bid = bounty(c.list, c.events, c.today);
    let bounty_title = bid.as_ref().and_then(|id| c.list.iter().find(|t| &t.id == id)).map(|t| t.title.clone());
    let held = inventory(c.events, c.now_ms).iter().filter(|o| o.hold.as_ref().is_some_and(|h| h.state == "held")).count();
    let combo = combo_count(c.events, c.now_ms);
    let last_done = c.events.iter().rev().find(|e| matches!(e.kind, EventKind::TaskDone { favor, .. } if favor > 0)).map(|e| e.at_ms);
    json!({
        "favor": b.favor, "debt": b.debt, "shards": b.shards, "xp": b.xp, "done": b.done,
        "level": level, "level_title": level_title(level), "title": title,
        "floor": level_floor(level), "next": level_floor(level + 1),
        "chests": chests, "hand": hand,
        "momentum": charges(c.events, "momentum"), "double": charges(c.events, "double"),
        "bounty": bid, "bounty_title": bounty_title,
        "combo": combo, "combo_until_ms": if combo > 0 { last_done.map(|t| t + COMBO_WINDOW_MS) } else { None },
        "price_up": b.debt >= PRICE_TIER_DEBT, "held": held, "equipped": eq,
    })
}

fn buy(c: &Ctx, settings: &BTreeMap<String, Value>, arg: &Value) -> Result<(Value, Vec<Event>), String> {
    let b = balance(c.events);
    let id = s(arg, "item")?;
    let id_new = format!("buy:{}", uuid::Uuid::new_v4());
    if let Some(cos) = cosmetic(id) {
        if owned_cosmetics(c.events).contains(id) {
            return Err("you already own this".into());
        }
        if level_for(b.xp) < cos.4 {
            return Err(format!("unlocks at level {}", cos.4));
        }
        if b.shards < cos.3 {
            return Err(format!("needs {} Shards; you have {}. Open chests to find Shards.", cos.3, b.shards));
        }
        let ev = Event::with_id(id_new, c.device, c.now_ms, EventKind::ItemBought { item: id.into(), name: cos.2.into(), kind: "digital".into(), cost: cos.3, currency: "shards".into(), minutes: 0, coupon: None });
        return Ok((json!({"name": cos.2, "kind": "digital", "cost": cos.3, "currency": "shards"}), vec![ev]));
    }
    let item = shop_items(settings).into_iter().find(|i| i.id == id).ok_or("that reward is no longer in the shop")?;
    let mut cost = price(&item, b.debt);
    let mut out = Vec::new();
    let coupon = arg.get("coupon").and_then(Value::as_str).map(str::to_string);
    if let Some(card) = &coupon {
        if !hand(c.events).iter().any(|(cid, k)| cid == card && k == "coupon") {
            return Err("that coupon is not in your hand".into());
        }
        if cost > 100 {
            return Err("coupons cover rewards of up to 100 Favor".into());
        }
        cost = 0;
        out.push(Event::with_id(format!("play:{card}"), c.device, c.now_ms, EventKind::CardPlayed { card: card.clone(), kind: "coupon".into() }));
    }
    if b.favor < cost {
        return Err(format!("needs {cost} Favor; you have {}. Finish a few tasks first!", b.favor));
    }
    out.push(Event::with_id(id_new, c.device, c.now_ms, EventKind::ItemBought { item: item.id.clone(), name: item.name.clone(), kind: item.kind.clone(), cost, currency: "favor".into(), minutes: item.minutes, coupon }));
    Ok((json!({"name": item.name, "kind": item.kind, "cost": cost, "currency": "favor", "minutes": item.minutes}), out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(id: &str, at: i64, kind: EventKind) -> Event {
        Event::with_id(id.into(), "dev", at, kind)
    }
    fn done(id: &str, at: i64, favor: i64, source: &str) -> Event {
        ev(id, at, EventKind::TaskDone { title: id.into(), grade: "easy".into(), favor, source: Some(source.into()), buffs: vec![] })
    }

    #[test]
    fn levels_grow() {
        assert_eq!(level_floor(1), 0);
        assert_eq!(level_floor(2), 100);
        assert_eq!(level_floor(3), 250);
        assert_eq!(level_floor(4), 450);
        assert_eq!(level_for(0), 1);
        assert_eq!(level_for(99), 1);
        assert_eq!(level_for(100), 2);
        assert_eq!(level_for(449), 3);
        assert_eq!(level_title(9), "Pathfinder");
    }

    #[test]
    fn bigger_tasks_roll_better_chests() {
        let mut rng = Rng::new(7);
        let count = |w: f64, rng: &mut Rng| (0..20000).filter(|_| roll_tier(w, rng) != "common").count();
        let small = count(1.0, &mut rng);
        let big = count(5.0, &mut rng);
        assert!(big > small + 2000, "{small} {big}");
        // Loot always pays at least a little, and rarer tiers pay more.
        let (f1, _, _) = roll_loot("common", 10, &mut rng);
        let (f4, s4, c4) = roll_loot("legendary", 10, &mut rng);
        assert!(f1 >= 1 && f4 >= 40 && s4 >= 20 && !c4.is_empty());
    }

    #[test]
    fn chests_count_only_when_opened() {
        let mut e = vec![done("d1", 1, 10, "kw:a"), ev("chest:d1", 1, EventKind::ChestRolled { tier: "rare".into(), source: "d1".into(), favor: 7, shards: 4, cards: vec!["momentum".into()] })];
        assert_eq!(balance(&e).favor, 10);
        assert!(hand(&e).is_empty());
        e.push(ev("open:chest:d1", 2, EventKind::ChestOpened { chest: "chest:d1".into() }));
        let b = balance(&e);
        assert_eq!((b.favor, b.xp, b.shards), (17, 17, 4));
        assert_eq!(hand(&e), vec![("chest:d1#0".to_string(), "momentum".to_string())]);
        e.push(ev("play:chest:d1#0", 3, EventKind::CardPlayed { card: "chest:d1#0".into(), kind: "momentum".into() }));
        assert_eq!(charges(&e, "momentum"), 3);
        assert!(hand(&e).is_empty());
        e.push(ev("d2", 4, EventKind::TaskDone { title: "x".into(), grade: "easy".into(), favor: 15, source: None, buffs: vec!["momentum".into()] }));
        assert_eq!(charges(&e, "momentum"), 2);
    }

    #[test]
    fn collector_holds_returns_and_destroys() {
        let buy = |id: &str, at: i64| ev(id, at, EventKind::ItemBought { item: "treat".into(), name: id.into(), kind: "real".into(), cost: 120, currency: "favor".into(), minutes: 0, coupon: None });
        let miss = |id: &str, at: i64, src: &str| ev(id, at, EventKind::TaskMissed { title: "Taxes".into(), grade: "hard".into(), debt: 30, source: Some(src.into()) });
        let base = vec![done("d0", 0, 500, "kw:z"), buy("b1", 10), buy("b2", 20), miss("m1", 100, "kw:tax")];
        // Newest unenjoyed reward is held.
        let inv = inventory(&base, 200);
        assert_eq!(inv[1].hold.as_ref().unwrap().state, "held");
        assert!(inv[0].hold.is_none());
        // Finishing the task late returns it.
        let mut late = base.clone();
        late.push(done("d1", 300, 15, "kw:tax"));
        assert_eq!(inventory(&late, 400)[1].hold.as_ref().unwrap().state, "returned");
        // Ransom returns it too.
        let mut paid = base.clone();
        paid.push(ev("r", 300, EventKind::RansomPaid { bought: "b2".into(), amount: 60 }));
        assert_eq!(inventory(&paid, 400)[1].hold.as_ref().unwrap().state, "returned");
        assert_eq!(balance(&paid).favor, 500 - 240 - 60);
        // After 72 hours it is gone.
        assert_eq!(inventory(&base, 100 + HOLD_MS)[1].hold.as_ref().unwrap().state, "destroyed");
        // Untagged misses (0 Debt) never take anything.
        let free = vec![buy("b1", 10), ev("m", 100, EventKind::TaskMissed { title: "x".into(), grade: "easy".into(), debt: 0, source: None })];
        assert!(inventory(&free, 200)[0].hold.is_none());
    }

    #[test]
    fn game_boons_join_the_shop_but_are_never_saved_in_it() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
        let boons = json!([{"id": "boon:test:lives", "name": "Full lives (Test)", "kind": "real", "cost": 40}]);
        let mut e = vec![done("d0", 0, 100, "kw:z"), views::setting_event("dev", "game_boons", boons)];
        let mut rng = Rng::new(1);
        let all = e.clone();
        let c = Ctx { events: &all, list: &[], device: "dev", now_ms: 1000, today };
        let (shop, _) = api("shop", &json!({}), &c, &mut rng).unwrap();
        let item = shop["items"].as_array().unwrap().iter().find(|i| i["id"] == "boon:test:lives").unwrap().clone();
        assert_eq!(item["kind"], "game");
        let (_, saved) = api("save_shop", &json!({"items": shop["items"]}), &c, &mut rng).unwrap();
        let saved_items = match &saved[0].kind { EventKind::ItemSet { fields, .. } => fields["value"]["items"].clone(), _ => unreachable!() };
        assert!(saved_items.as_array().unwrap().iter().all(|i| i["id"] != "boon:test:lives"));
        let (_, bought) = api("buy", &json!({"item": "boon:test:lives"}), &c, &mut rng).unwrap();
        e.extend(bought);
        assert_eq!(balance(&e).favor, 60);
        assert!(inventory(&e, 2000).iter().any(|o| o.item == "boon:test:lives" && !o.redeemed));
    }

    #[test]
    fn shop_buys_with_favor_shards_and_coupons() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
        let mut e = vec![done("d0", 0, 150, "kw:z")];
        let c = |e: &Vec<Event>| Ctx { events: &e[..], list: &[], device: "dev", now_ms: 1000, today }.events.to_vec();
        let mut rng = Rng::new(1);
        let run = |e: &Vec<Event>, cmd: &str, arg: Value, rng: &mut Rng| {
            let all = c(e);
            api(cmd, &arg, &Ctx { events: &all, list: &[], device: "dev", now_ms: 1000, today }, rng)
        };
        let (_, ev1) = run(&e, "buy", json!({"item": "treat"}), &mut rng).unwrap();
        e.extend(ev1);
        assert_eq!(balance(&e).favor, 30);
        assert!(run(&e, "buy", json!({"item": "treat"}), &mut rng).is_err());
        // Cosmetics need Shards and a level.
        assert!(run(&e, "buy", json!({"item": "effect:fireworks"}), &mut rng).unwrap_err().contains("Shards"));
        e.push(ev("chest:x", 5, EventKind::ChestRolled { tier: "epic".into(), source: "d0".into(), favor: 0, shards: 50, cards: vec!["coupon".into()] }));
        e.push(ev("open:chest:x", 6, EventKind::ChestOpened { chest: "chest:x".into() }));
        let (_, ev2) = run(&e, "buy", json!({"item": "effect:fireworks"}), &mut rng).unwrap();
        e.extend(ev2);
        assert_eq!(balance(&e).shards, 20);
        let (_, ev3) = run(&e, "equip", json!({"slot": "effect", "id": "effect:fireworks"}), &mut rng).unwrap();
        e.extend(ev3);
        assert_eq!(equipped(&views::settings(&e))["effect"], "effect:fireworks");
        // A coupon makes a cheap reward free.
        let (r, ev4) = run(&e, "buy", json!({"item": "episode", "coupon": "chest:x#0"}), &mut rng).unwrap();
        assert_eq!(r["cost"], 0);
        e.extend(ev4);
        assert!(hand(&e).is_empty());
        // Playtime from the shop counts as playtime.
        e.push(done("d9", 7, 100, "kw:y"));
        let (_, ev5) = run(&e, "buy", json!({"item": "play30"}), &mut rng).unwrap();
        e.extend(ev5);
        assert_eq!(balance(&e).playtime_secs, 1800);
        // Enjoying a reward.
        let inv = inventory(&e, 2000);
        let (_, ev6) = run(&e, "redeem", json!({"bought": inv[0].id}), &mut rng).unwrap();
        e.extend(ev6);
        assert!(inventory(&e, 2000)[0].redeemed);
    }

    #[test]
    fn catch_up_pays_levels_once() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
        let mut rng = Rng::new(3);
        let mut e = vec![done("d0", 0, 260, "kw:z")];
        let add = catch_up(&e, "dev", 1, today, &mut rng);
        assert_eq!(add.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["chest:level:2", "chest:level:3"]);
        e.extend(add);
        assert!(catch_up(&e, "dev", 1, today, &mut rng).is_empty());
    }

    #[test]
    fn badges_from_history() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
        let e: Vec<Event> = (0..12).map(|i| done(&format!("d{i}"), i, 10, "kw:a")).collect();
        let b = badges_json(&e, &[], today);
        let q = b.iter().find(|x| x["id"] == "quests").unwrap();
        assert_eq!(q["tier"], 1);
        assert_eq!(q["next"], 100);
    }
}
