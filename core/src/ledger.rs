//! The economy as an append-only event log. Nothing is ever edited or deleted; balances are
//! sums over events, so two devices that hold the same events always agree.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    /// A task or habit was captured into the inbox.
    Captured { title: String, line: String },
    /// Finished: pays Favor (also counts as XP). `source` names the task in its source app
    /// (e.g. `sp:<task id>`) when it came from an adapter.
    TaskDone {
        title: String,
        grade: String,
        favor: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<String>,
        /// Bonuses that raised `favor` (e.g. `bounty`, `combo:3`, `early`, `momentum`); see
        /// `rewards`. Already included in `favor`; kept so cards and badges can count them.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        buffs: Vec<String>,
    },
    /// Missed: adds Debt (0 for untagged items).
    TaskMissed {
        title: String,
        grade: String,
        debt: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<String>,
    },
    /// Favor spent in the shop.
    FavorSpent { amount: i64, reason: String },
    /// Debt paid off or forgiven.
    DebtCleared { amount: i64, reason: String },
    /// Debt added outside a task, e.g. overriding a gate (the reason is the typed excuse).
    DebtAdded { amount: i64, reason: String },
    /// Playtime voucher bought: `cost` Favor for `minutes` of game time.
    PlaytimeBought { minutes: i64, cost: i64 },
    /// Game time used up (written every few minutes while a gated game runs).
    PlaytimeUsed { seconds: i64, game: String },
    /// Creates or edits a built-in task: each field is last-writer-wins (see `items`).
    ItemSet { item: String, fields: serde_json::Map<String, serde_json::Value> },
    /// A finished timer or pomodoro session. `kind` is `focus`, `break` or `timer`.
    TimeLogged {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item: Option<String>,
        start_ms: i64,
        minutes: i64,
        kind: String,
    },
    /// A chest dropped (for a finished task, a new level or a clean week). Its contents are
    /// rolled when it drops (so every device agrees) but count only once it is opened.
    ChestRolled {
        tier: String,
        source: String,
        #[serde(default)]
        favor: i64,
        #[serde(default)]
        shards: i64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        cards: Vec<String>,
    },
    /// A chest was opened in the app (event id `open:<chest id>`): its loot now counts.
    ChestOpened { chest: String },
    /// Bought in the shop. `currency` is `favor` or `shards`; `kind` is `real`, `playtime`,
    /// `game` or `digital`. Playtime adds `minutes` of game time.
    ItemBought {
        item: String,
        name: String,
        kind: String,
        cost: i64,
        currency: String,
        #[serde(default)]
        minutes: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        coupon: Option<String>,
    },
    /// A bought real-life or in-game reward was enjoyed or claimed (event id `redeem:<bought>`).
    ItemRedeemed { bought: String },
    /// Favor paid to the Collector to get a held item back.
    RansomPaid { bought: String, amount: i64 },
    /// A Boon card from a chest was played (event id `play:<card id>`).
    CardPlayed { card: String, kind: String },
    /// A bad habit log: `slip` (did it; `amount` times or minutes, negative = undo) or `urge`
    /// (felt the urge and did not give in).
    HabitLogged { item: String, kind: String, amount: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: String,
    pub device: String,
    pub at_ms: i64,
    #[serde(flatten)]
    pub kind: EventKind,
}

impl Event {
    pub fn new(device: &str, kind: EventKind) -> Self {
        Event { id: uuid::Uuid::new_v4().to_string(), device: device.to_string(), at_ms: now_ms(), kind }
    }

    /// An event with a fixed id. Adapters use ids derived from the source (such as
    /// `sp:done:<task id>`), so two devices importing the same task create the same event and
    /// sync merges them into one: the reward can never be paid twice.
    pub fn with_id(id: String, device: &str, at_ms: i64, kind: EventKind) -> Self {
        Event { id, device: device.to_string(), at_ms, kind }
    }
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Balance {
    /// Favor earned minus Favor spent.
    pub favor: i64,
    /// Debt added minus Debt cleared, never below 0.
    pub debt: i64,
    /// Every Favor point ever earned; never goes down.
    pub xp: i64,
    pub done: u32,
    pub missed: u32,
    /// Playtime bought minus playtime used, in seconds. Below 0 when a game ran past its
    /// voucher; the next voucher pays that back first.
    pub playtime_secs: i64,
    /// Shards from opened chests minus Shards spent on cosmetics.
    pub shards: i64,
}

/// Balances are always computed from the events, never stored.
pub fn balance(events: &[Event]) -> Balance {
    let mut b = Balance::default();
    let mut debt: i64 = 0;
    let opened: std::collections::HashSet<&str> =
        events.iter().filter_map(|e| if let EventKind::ChestOpened { chest } = &e.kind { Some(chest.as_str()) } else { None }).collect();
    for e in events {
        match &e.kind {
            EventKind::TaskDone { favor, .. } => {
                b.favor += favor;
                b.xp += favor;
                b.done += 1;
            }
            EventKind::TaskMissed { debt: d, .. } => {
                debt += d;
                b.missed += 1;
            }
            EventKind::FavorSpent { amount, .. } => b.favor -= amount,
            EventKind::DebtCleared { amount, .. } => debt = (debt - amount).max(0),
            EventKind::DebtAdded { amount, .. } => debt += amount,
            EventKind::PlaytimeBought { minutes, cost } => {
                b.favor -= cost;
                b.playtime_secs += minutes * 60;
            }
            EventKind::PlaytimeUsed { seconds, .. } => b.playtime_secs -= seconds,
            EventKind::ChestRolled { favor, shards, .. } if opened.contains(e.id.as_str()) => {
                b.favor += favor;
                b.xp += favor;
                b.shards += shards;
            }
            EventKind::ItemBought { cost, currency, minutes, kind, .. } => {
                if currency == "shards" {
                    b.shards -= cost;
                } else {
                    b.favor -= cost;
                }
                if kind == "playtime" {
                    b.playtime_secs += minutes * 60;
                }
            }
            EventKind::RansomPaid { amount, .. } => b.favor -= amount,
            EventKind::Captured { .. }
            | EventKind::ItemSet { .. }
            | EventKind::TimeLogged { .. }
            | EventKind::ChestRolled { .. }
            | EventKind::ChestOpened { .. }
            | EventKind::ItemRedeemed { .. }
            | EventKind::CardPlayed { .. }
            | EventKind::HabitLogged { .. } => {}
        }
    }
    b.debt = debt.max(0);
    b
}

/// Union of event lists: deduplicated by id, sorted by time then id (same order everywhere).
pub fn merge<I: IntoIterator<Item = Event>>(lists: I) -> Vec<Event> {
    let mut by_id: BTreeMap<String, Event> = BTreeMap::new();
    for e in lists {
        by_id.entry(e.id.clone()).or_insert(e);
    }
    let mut all: Vec<Event> = by_id.into_values().collect();
    all.sort_by(|a, b| a.at_ms.cmp(&b.at_ms).then_with(|| a.id.cmp(&b.id)));
    all
}

/// Reads a JSON Lines event file. Missing file = no events. Bad lines are skipped and counted,
/// so one damaged line (e.g. a half-synced file) never loses the rest.
pub fn read_events(path: &Path) -> io::Result<(Vec<Event>, usize)> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok((Vec::new(), 0)),
        Err(e) => return Err(e),
    };
    let mut events = Vec::new();
    let mut bad = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        match serde_json::from_str::<Event>(line) {
            Ok(e) => events.push(e),
            Err(_) => bad += 1,
        }
    }
    Ok((events, bad))
}

/// Writes events to a file atomically (temp file + rename), so readers never see half a file.
pub fn write_events(path: &Path, events: &[Event]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("jsonl.tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        for e in events {
            writeln!(f, "{}", serde_json::to_string(e).map_err(io::Error::other)?)?;
        }
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

/// The device's local ledger: the merged view of all known events.
pub struct Ledger {
    pub path: PathBuf,
}

impl Ledger {
    pub fn new(path: PathBuf) -> Self {
        Ledger { path }
    }

    /// All known events, deduplicated by id (the file may hold a line twice when two
    /// processes received the same event at once) and in ledger order.
    pub fn events(&self) -> io::Result<Vec<Event>> {
        Ok(merge(read_events(&self.path)?.0))
    }

    /// Every event as stored, including kinds this version does not know (written by a newer
    /// app version on another device). Sync passes these on untouched, so nothing is lost
    /// when versions differ.
    pub fn records(&self) -> io::Result<Vec<Record>> {
        Ok(merge_records(read_records(&self.path)?.0))
    }

    /// Appends records this ledger does not hold yet; returns how many were new. Appending
    /// (instead of rewriting the file) means a sync running in the background can never lose
    /// an event the app writes at the same moment.
    pub fn add_records(&self, incoming: &[Record]) -> io::Result<usize> {
        let have: std::collections::HashSet<String> = self.records()?.into_iter().map(|r| r.id).collect();
        let mut seen = std::collections::HashSet::new();
        let new: Vec<&Record> = incoming.iter().filter(|r| !have.contains(&r.id) && seen.insert(r.id.clone())).collect();
        if new.is_empty() {
            return Ok(0);
        }
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut text = String::new();
        for r in &new {
            text.push_str(&r.line);
            text.push('\n');
        }
        let mut f = OpenOptions::new().create(true).append(true).open(&self.path)?;
        f.write_all(text.as_bytes())?;
        Ok(new.len())
    }

    pub fn append(&self, event: &Event) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut f = OpenOptions::new().create(true).append(true).open(&self.path)?;
        writeln!(f, "{}", serde_json::to_string(event).map_err(io::Error::other)?)
    }

    pub fn replace_all(&self, events: &[Event]) -> io::Result<()> {
        write_events(&self.path, events)
    }
}

/// One stored event, kept as its original JSON line. Only the fields every event has are
/// read, so events of kinds this version does not know still sync and are never dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub id: String,
    pub device: String,
    pub at_ms: i64,
    /// The event exactly as written (one JSON object, no newline).
    pub line: String,
}

#[derive(Deserialize)]
struct Head {
    id: String,
    #[serde(default)]
    device: String,
    #[serde(default)]
    at_ms: i64,
}

impl Record {
    /// Reads the common fields of one JSON line; `None` if it is not an event at all.
    pub fn parse(line: &str) -> Option<Record> {
        let line = line.trim();
        let v: serde_json::Value = serde_json::from_str(line).ok()?;
        if !v.is_object() {
            return None;
        }
        let h: Head = serde_json::from_value(v).ok()?;
        if h.id.is_empty() {
            return None;
        }
        Some(Record { id: h.id, device: h.device, at_ms: h.at_ms, line: line.to_string() })
    }

    pub fn from_event(e: &Event) -> Record {
        Record {
            id: e.id.clone(),
            device: e.device.clone(),
            at_ms: e.at_ms,
            line: serde_json::to_string(e).unwrap_or_default(),
        }
    }

    /// The typed event, if this version knows its kind.
    pub fn event(&self) -> Option<Event> {
        serde_json::from_str(&self.line).ok()
    }
}

/// Same as [`merge`], for records.
pub fn merge_records<I: IntoIterator<Item = Record>>(lists: I) -> Vec<Record> {
    let mut by_id: BTreeMap<String, Record> = BTreeMap::new();
    for r in lists {
        by_id.entry(r.id.clone()).or_insert(r);
    }
    let mut all: Vec<Record> = by_id.into_values().collect();
    all.sort_by(|a, b| a.at_ms.cmp(&b.at_ms).then_with(|| a.id.cmp(&b.id)));
    all
}

/// Reads a JSON Lines event file as records. Missing file = none; unreadable lines are counted.
pub fn read_records(path: &Path) -> io::Result<(Vec<Record>, usize)> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok((Vec::new(), 0)),
        Err(e) => return Err(e),
    };
    let mut out = Vec::new();
    let mut bad = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        match Record::parse(line) {
            Some(r) => out.push(r),
            None => bad += 1,
        }
    }
    Ok((out, bad))
}

/// Writes records atomically (temp file + rename).
pub fn write_records(path: &Path, records: &[Record]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("jsonl.tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        for r in records {
            writeln!(f, "{}", r.line)?;
        }
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(id: &str, at: i64, kind: EventKind) -> Event {
        Event { id: id.into(), device: "d".into(), at_ms: at, kind }
    }

    #[test]
    fn balance_is_computed() {
        let events = vec![
            ev("1", 1, EventKind::TaskDone { title: "a".into(), grade: "easy".into(), favor: 10, source: None, buffs: vec![] }),
            ev("2", 2, EventKind::TaskMissed { title: "b".into(), grade: "hard".into(), debt: 18, source: None }),
            ev("3", 3, EventKind::FavorSpent { amount: 4, reason: "tea".into() }),
            ev("4", 4, EventKind::DebtCleared { amount: 30, reason: "late".into() }),
        ];
        let b = balance(&events);
        assert_eq!((b.favor, b.debt, b.xp, b.done, b.missed), (6, 0, 10, 1, 1));
    }

    #[test]
    fn unknown_kinds_survive_as_records() {
        let dir = tempfile::tempdir().unwrap();
        let l = Ledger::new(dir.path().join("events.jsonl"));
        l.append(&ev("a", 1, EventKind::FavorSpent { amount: 1, reason: String::new() })).unwrap();
        let future = Record::parse(r#"{"id":"b","device":"X","at_ms":2,"type":"from_the_future","x":1}"#).unwrap();
        assert_eq!(l.add_records(&[future.clone(), future.clone()]).unwrap(), 1);
        assert_eq!(l.add_records(std::slice::from_ref(&future)).unwrap(), 0);
        assert_eq!(l.events().unwrap().len(), 1);
        let recs = l.records().unwrap();
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[1].line, future.line);
        assert!(recs[1].event().is_none());
    }

    #[test]
    fn duplicate_lines_count_once() {
        let dir = tempfile::tempdir().unwrap();
        let l = Ledger::new(dir.path().join("events.jsonl"));
        let e = ev("a", 1, EventKind::TaskDone { title: "t".into(), grade: "easy".into(), favor: 10, source: None, buffs: vec![] });
        l.append(&e).unwrap();
        l.append(&e).unwrap();
        assert_eq!(balance(&l.events().unwrap()).favor, 10);
    }

    #[test]
    fn playtime_and_added_debt() {
        let events = vec![
            ev("1", 1, EventKind::TaskDone { title: "a".into(), grade: "hard".into(), favor: 100, source: None, buffs: vec![] }),
            ev("2", 2, EventKind::PlaytimeBought { minutes: 30, cost: 30 }),
            ev("3", 3, EventKind::PlaytimeUsed { seconds: 600, game: "g".into() }),
            ev("4", 4, EventKind::DebtAdded { amount: 20, reason: "override".into() }),
        ];
        let b = balance(&events);
        assert_eq!((b.favor, b.playtime_secs, b.debt, b.xp), (70, 1200, 20, 100));
    }

    #[test]
    fn merge_dedupes_and_orders() {
        let a = ev("x", 5, EventKind::FavorSpent { amount: 1, reason: String::new() });
        let b = ev("y", 3, EventKind::FavorSpent { amount: 2, reason: String::new() });
        let merged = merge(vec![a.clone(), b.clone(), a.clone()]);
        assert_eq!(merged.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["y", "x"]);
    }
}
