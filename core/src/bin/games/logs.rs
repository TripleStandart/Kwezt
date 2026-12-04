//! `kwezt-games logs` and the helper's log watcher: lines in a game's log turn into banners
//! and well-timed nudges (see `kwezt_core::logwatch`). Never Favor: that comes from tasks only.

use super::Ctx;
use kwezt_core::gate::{self, Decision, GateMode};
use kwezt_core::items;
use kwezt_core::ledger::{balance, Event};
use kwezt_core::logwatch::{self, Action, Pack, Tail};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub fn dir(ctx: &Ctx) -> std::path::PathBuf {
    ctx.dir.join("watchers")
}

fn packs(ctx: &Ctx, quiet: bool) -> Vec<Pack> {
    let l = logwatch::load_dir(&dir(ctx));
    if !quiet {
        for p in &l.problems {
            eprintln!("Skipped log watcher {p}");
        }
    }
    l.packs
}

/// Values a reaction's text can use besides the pattern's own `{names}`.
fn values(events: &[Event], ctx: &Ctx) -> HashMap<String, String> {
    let b = balance(events);
    let today = chrono::Local::now().date_naive();
    let tasks = items::tasks(events);
    let next = items::focus(&tasks, today).into_iter().next().map(|f| f.title).unwrap_or_else(|| "add one in Kwezt".into());
    let mut v = HashMap::new();
    v.insert("next".into(), next);
    v.insert("favor".into(), b.favor.to_string());
    v.insert("debt".into(), b.debt.to_string());
    v.insert("playtime".into(), format!("{} min", b.playtime_secs.max(0) / 60));
    let _ = ctx;
    v
}

/// What a stop point says, if anything: a reason to stop now, or now and then the next quest.
fn stop_point(events: &[Event], ctx: &Ctx, last_nudge: &mut Option<Instant>) -> Option<(String, &'static str)> {
    let b = balance(events);
    if let Decision::Block(why) = gate::decide(&b, &ctx.settings.gate) {
        return Some((format!("Good moment to stop: games are locked. {why}"), "bane"));
    }
    if ctx.settings.gate.mode == GateMode::Playtime && b.playtime_secs <= 0 {
        return Some(("Good moment to stop: your playtime is used up.".into(), "bane"));
    }
    let today = chrono::Local::now().date_naive();
    let tasks = items::tasks(events);
    let focus = items::focus(&tasks, today);
    if let Some(f) = focus.iter().find(|f| format!("{:?}", f.urgency) == "Overdue") {
        return Some((format!("Good moment to stop: {} is overdue.", f.title), "bane"));
    }
    if last_nudge.is_some_and(|t| t.elapsed() < Duration::from_secs(30 * 60)) {
        return None;
    }
    let f = focus.iter().find(|f| format!("{:?}", f.urgency) == "Today")?;
    *last_nudge = Some(Instant::now());
    Some((format!("Paused? Quick quest while you're at it: {}", f.title), "info"))
}

/// The helper's side: follows every watcher pack's log.
pub struct Watcher {
    packs: Vec<Pack>,
    tails: Vec<Tail>,
    counts: HashMap<(usize, usize), u32>,
    fired: HashMap<(usize, usize), Instant>,
    last_load: Instant,
    last_look: Instant,
    last_nudge: Option<Instant>,
}

impl Watcher {
    pub fn new() -> Watcher {
        Watcher {
            packs: Vec::new(),
            tails: Vec::new(),
            counts: HashMap::new(),
            fired: HashMap::new(),
            last_load: Instant::now() - Duration::from_secs(3600),
            last_look: Instant::now() - Duration::from_secs(3600),
            last_nudge: None,
        }
    }

    /// Looks at the logs every 2 s. Returns banners to show: (text, kind).
    pub fn tick(&mut self, ctx: &Ctx) -> Vec<(String, &'static str)> {
        let mut out = Vec::new();
        if self.last_load.elapsed() >= Duration::from_secs(30) {
            self.last_load = Instant::now();
            let packs = packs(ctx, true);
            if packs != self.packs {
                self.tails = packs.iter().map(|_| Tail::default()).collect();
                self.counts.clear();
                self.packs = packs;
            }
        }
        if self.packs.is_empty() || self.last_look.elapsed() < Duration::from_secs(2) {
            return out;
        }
        self.last_look = Instant::now();
        let mut events: Option<Vec<Event>> = None;
        for (pi, pack) in self.packs.iter().enumerate() {
            let Some(path) = pack.log_path() else { continue };
            let lines = self.tails[pi].new_lines(&path).unwrap_or_default();
            for line in lines {
                for (ri, rule) in pack.rules.iter().enumerate() {
                    let Some(kept) = logwatch::matches(&rule.when, &line) else { continue };
                    let cooldown = Duration::from_secs(rule.cooldown_secs.unwrap_or(20));
                    if rule.action == Action::Count {
                        let c = self.counts.entry((pi, ri)).or_insert(0);
                        *c += 1;
                        if *c % rule.every.max(1) != 0 {
                            continue;
                        }
                    }
                    if self.fired.get(&(pi, ri)).is_some_and(|t| t.elapsed() < cooldown) {
                        continue;
                    }
                    self.fired.insert((pi, ri), Instant::now());
                    let ev = events.get_or_insert_with(|| ctx.ledger.events().unwrap_or_default());
                    match rule.action {
                        Action::StopPoint => {
                            if let Some(b) = stop_point(ev, ctx, &mut self.last_nudge) {
                                out.push(b);
                            }
                        }
                        Action::Banner | Action::Count => {
                            let mut v = values(ev, ctx);
                            v.extend(kept);
                            v.insert("count".into(), self.counts.get(&(pi, ri)).copied().unwrap_or(0).to_string());
                            v.insert("game".into(), pack.game.clone());
                            out.push((logwatch::fill(&rule.text, &v), "info"));
                        }
                    }
                }
            }
        }
        out
    }
}

pub fn cmd_logs(ctx: &Ctx, args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str).unwrap_or("list") {
        "list" => {
            let list = packs(ctx, false);
            if list.is_empty() {
                println!("No log watchers yet. Add one with: kwezt-games logs add minecraft");
                println!("Or write your own JSON file in {} (see games/README.md).", dir(ctx).display());
            }
            for p in &list {
                let path = p.log_path().map(|l| l.display().to_string()).unwrap_or_default();
                let found = p.log_path().is_some_and(|l| l.exists());
                println!("{}: {} rule(s), log {}{}", p.game, p.rules.len(), path, if found { "" } else { " (not found yet)" });
            }
            println!("Starter watchers: {}", logwatch::STARTERS.join(", "));
            Ok(())
        }
        "add" => {
            let name = args.get(1).ok_or_else(|| format!("name a starter watcher: {}", logwatch::STARTERS.join(", ")))?;
            let pack = logwatch::starter(name).ok_or_else(|| format!("no starter watcher called {name}. There are: {}", logwatch::STARTERS.join(", ")))?;
            std::fs::create_dir_all(dir(ctx)).map_err(|e| e.to_string())?;
            let path = dir(ctx).join(format!("{}.json", kwezt_core::boons::slug(&pack.game)));
            std::fs::write(&path, serde_json::to_string_pretty(&pack).unwrap() + "\n").map_err(|e| e.to_string())?;
            println!("Added the {} log watcher: {}", pack.game, path.display());
            match pack.log_path() {
                Some(l) if l.exists() => println!("Found its log: {}", l.display()),
                Some(l) => println!("Its log is not there yet ({}); it is picked up once the game writes it.", l.display()),
                None => {}
            }
            println!("Kwezt reacts while it runs in the background (kwezt-games start).");
            Ok(())
        }
        "test" => {
            // Runs a watcher over its whole current log and shows what would have happened.
            let list = packs(ctx, false);
            let which = args.get(1).map(|s| s.to_lowercase());
            let pack = list
                .iter()
                .find(|p| which.as_ref().is_none_or(|w| p.game.to_lowercase().contains(w.as_str())))
                .ok_or("no matching log watcher (see kwezt-games logs list)")?;
            let path = match args.get(2) {
                Some(f) => std::path::PathBuf::from(f),
                None => pack.log_path().ok_or("the watcher has no log file")?,
            };
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let events = ctx.ledger.events().unwrap_or_default();
            let base = values(&events, ctx);
            let mut hits = 0;
            let mut counts: HashMap<usize, u32> = HashMap::new();
            for line in text.lines() {
                for (ri, rule) in pack.rules.iter().enumerate() {
                    if let Some(kept) = logwatch::matches(&rule.when, line) {
                        hits += 1;
                        let c = counts.entry(ri).or_insert(0);
                        *c += 1;
                        let reaction = match rule.action {
                            Action::StopPoint => "stop point (reminds you of locked games, used-up playtime or overdue quests)".to_string(),
                            Action::Count if *c % rule.every.max(1) != 0 => format!("counted ({}/{})", *c % rule.every.max(1), rule.every),
                            _ => {
                                let mut v = base.clone();
                                v.extend(kept);
                                v.insert("count".into(), c.to_string());
                                v.insert("game".into(), pack.game.clone());
                                format!("banner: {}", logwatch::fill(&rule.text, &v))
                            }
                        };
                        println!("{}\n   -> {reaction}", line.trim());
                    }
                }
            }
            println!("{hits} matching line(s) in {}.", path.display());
            Ok(())
        }
        "folder" | "where" => {
            println!("{}", dir(ctx).display());
            Ok(())
        }
        other => Err(format!("unknown logs command \"{other}\". Use list, add <starter>, test [game] [file] or folder")),
    }
}
