//! `kwezt-games`: Kwezt inside games (Tier 1.5, no per-game code). First target: RetroArch.
//!
//! - `watch` follows the Kwezt ledger (including events synced from the phone) and shows a
//!   banner in the running game for every finished quest; a missed graded quest pauses the
//!   game for a few seconds (a bane).
//! - `buy` spends Favor on a boon from a boon pack (JSON, see `kwezt_core::boons`) and applies
//!   it to the running game through RetroArch's memory commands.
//!
//! Never touches online play: RetroAchievements hardcore mode or a netplay session block
//! pauses and memory changes (banners still show).

#[path = "games/find.rs"]
mod games_find;
#[path = "games/shop.rs"]
mod games_shop;
#[path = "games/logs.rs"]
mod games_logs;
#[path = "games/console.rs"]
mod games_console;
#[path = "games/bridge.rs"]
mod games_bridge;

use kwezt_core::achievements::{self, AchievementRules};
use kwezt_core::blocklist;
use kwezt_core::boons::{self, Pack};
use kwezt_core::gate::{self, Decision, GateMode, GateRules, Tick};
use kwezt_core::ledger::{balance, Event, EventKind, Ledger};
use kwezt_core::retroarch::{self, CfgInfo, RetroArch, Status};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::{IsTerminal, Write as _};
use std::process::{Command, Stdio};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread::sleep;
use std::time::{Duration, Instant};

const HELP: &str = "\
kwezt-games: Kwezt rewards and banes inside your games (RetroArch for now).

Usage: kwezt-games <command>

  setup              Turn on RetroArch's network commands (close RetroArch first)
  status             Check the connection, the running game and its boons
  watch              Keep running: banners for finished quests, a short pause for missed
                     ones. Leave it open in a terminal (or start it with your session)
  say \"<text>\"       Show a banner in the running game
  pause <seconds>    Try a bane: pause the game for that long (default 5)
  boons              List the boons for the running game
  buy <boon>         Spend Favor on a boon and apply it now
  gate -- <command>  Launcher gate: start a game only if Kwezt allows it (see steam-line)
  gate check         What a gated game would do right now (start or locked) and why
  gate steam on|off|list
                     Gate all Steam games at once (Steam must be closed), or undo it
  gate mode debt_only|playtime
                     Lock games only at the Debt limit, or also make them need playtime
  steam-line         Print the line to paste into a Steam game's Launch Options
  playtime           Show your playtime; playtime buy <minutes> buys more with Favor
  start              Run Kwezt in the background: banners, the block list guard, the HUD
  stop               Stop it      (autostart on|off: start it at every log-in)
  block scan         Find games on this computer (Steam, its games, game apps) to block while locked
  block add|remove|list
                     Change the block list (nothing is added unless you say so)
  hud on|off         Always-on-top corner HUD: Favor, Debt, game lock, most urgent tasks
  overlay start      Show Kwezt banners over your games for a few seconds when something
                     happens (desktop overlay; no window stays on screen)
  overlay stop       Turn the overlay off
  overlay autostart on|off
                     Start the overlay when you log in (Linux) or not
  steam connect <SteamID> <web API key>
                     Link Steam achievements (test mode only; Favor comes from tasks and habits)
  steam pull         Fetch new Steam achievements now (test mode only)
  ra connect <user> <web API key>
                     Link RetroAchievements (test mode only; Favor comes from tasks and habits)
  ra pull            Fetch new RetroAchievements unlocks now (test mode only)
  find               Make a boon for the running game: answer a few questions while you play
                     and Kwezt finds where the game keeps lives, coins or health
  console add skyrim Boons for PC games with a console or cheat codes (skyrim, gothic2, gtasa,
                     doom, ... or all): Kwezt types the game's own commands; console buy|list|check
  bridge add luanti <world folder>
                     Boons for games with a Kwezt mod (luanti, balatro): bridge list|check
  logs add minecraft Watch a game's log: banners for advancements, nudges when you pause
  logs list|test     Show log watchers, or test one against the game's current log
  peek <addr> [n]    Show n bytes of game memory at a hex address (for writing boon packs)
  where              Show the folders Kwezt uses
  help               Show this text

Boon packs are JSON files in the boons folder (see `kwezt-games where`).
";

#[derive(Serialize, Deserialize)]
struct Config {
    device_id: String,
    #[serde(default)]
    sync_folder: Option<PathBuf>,
}

/// Settings for games, in `games.json` next to the ledger. Every field is optional.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct GameSettings {
    /// RetroArch host and port; port 0 = read it from retroarch.cfg (default 55355).
    host: String,
    port: u16,
    /// Banner in the game when a quest is finished or missed.
    banners: bool,
    /// Seconds a missed graded quest pauses the game (0 = never pause).
    pause_on_miss_secs: u64,
    /// Longest pause for many misses at once.
    pause_max_secs: u64,
    /// Launcher gate rules (all provisional, see kwezt_core::gate).
    gate: GateRules,
    /// Achievement bonus rules (provisional, see kwezt_core::achievements).
    achievements: AchievementRules,
    /// Always-on-top HUD in a screen corner (Favor, Debt, lock, most urgent tasks). Off by default.
    hud: bool,
}

impl Default for GameSettings {
    fn default() -> Self {
        GameSettings { host: "127.0.0.1".into(), port: 0, banners: true, pause_on_miss_secs: 10, pause_max_secs: 60, gate: GateRules::default(), achievements: AchievementRules::default(), hud: false }
    }
}

fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("KWEZT_DATA_DIR") {
        return PathBuf::from(d);
    }
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("kwezt")
}

fn load_config(dir: &Path) -> Result<Config, String> {
    let path = dir.join("config.json");
    if let Ok(text) = std::fs::read_to_string(&path) {
        return serde_json::from_str(&text).map_err(|e| format!("{} is damaged: {e}", path.display()));
    }
    let cfg = Config { device_id: uuid::Uuid::new_v4().to_string(), sync_folder: None };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(&path, serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(cfg)
}

fn load_settings(dir: &Path) -> Result<GameSettings, String> {
    match std::fs::read_to_string(dir.join("games.json")) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("games.json is damaged: {e}")),
        Err(_) => Ok(GameSettings::default()),
    }
}

/// The first RetroArch settings file found, with what it says.
fn ra_cfg() -> Option<(PathBuf, CfgInfo)> {
    retroarch::find_configs().into_iter().find_map(|p| std::fs::read_to_string(&p).ok().map(|t| (p, retroarch::cfg_info(&t))))
}

struct Ctx {
    dir: PathBuf,
    cfg: Config,
    settings: GameSettings,
    ledger: Ledger,
}

impl Ctx {
    fn ra(&self) -> Result<RetroArch, String> {
        let port = if self.settings.port != 0 { self.settings.port } else { ra_cfg().map(|(_, c)| c.port).unwrap_or(retroarch::DEFAULT_PORT) };
        RetroArch::new(&self.settings.host, port).map_err(|e| e.to_string())
    }

    fn boons_dir(&self) -> PathBuf {
        self.dir.join("boons")
    }

    fn packs(&self) -> Vec<Pack> {
        match boons::load_dir(&self.boons_dir()) {
            Ok(l) => {
                for p in &l.problems {
                    eprintln!("Skipped boon pack {p}");
                }
                l.packs
            }
            Err(e) => {
                eprintln!("Cannot read {}: {e}", self.boons_dir().display());
                Vec::new()
            }
        }
    }
}

fn safety() -> Option<retroarch::Block> {
    retroarch::safety_check(ra_cfg().as_ref().map(|(_, c)| c))
}

fn running(ra: &RetroArch) -> Result<(String, Option<String>), String> {
    match ra.status().map_err(|e| e.to_string())? {
        Status::NoGame => Err("RetroArch is open but no game is running".into()),
        Status::Running { game, crc32, .. } => Ok((game, crc32)),
    }
}

/// Pauses the game for `secs`, pausing again if the player unpauses early, then resumes.
/// Returns false if nothing was paused (no game, or blocked).
fn pause_for(ra: &RetroArch, secs: u64) -> Result<bool, String> {
    if let Some(b) = safety() {
        println!("Not pausing: {b}.");
        return Ok(false);
    }
    let start = running(ra)?;
    ra.set_paused(true).map_err(|e| e.to_string())?;
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        sleep(Duration::from_millis(500).min(end.saturating_duration_since(Instant::now())));
        match ra.status() {
            Ok(Status::Running { paused, game, crc32, .. }) => {
                if (game, crc32) != start {
                    return Ok(true); // another game was started: leave it alone
                }
                if !paused && Instant::now() < end {
                    let _ = ra.set_paused(true);
                }
            }
            _ => return Ok(true),
        }
    }
    let _ = ra.set_paused(false);
    Ok(true)
}

fn cmd_setup() -> Result<(), String> {
    let found = retroarch::find_configs();
    if found.is_empty() {
        println!("No RetroArch settings found. Start RetroArch once, close it, then run this again.");
        println!("Looked in:");
        for p in retroarch::config_candidates() {
            println!("  {}", p.display());
        }
        return Ok(());
    }
    if retroarch::retroarch_running() {
        return Err("close RetroArch first (it rewrites its settings when it quits), then run kwezt-games setup again".into());
    }
    for p in found {
        match retroarch::enable_network_commands(&p) {
            Ok(true) => println!("Turned on network commands in {}", p.display()),
            Ok(false) => println!("Network commands were already on in {}", p.display()),
            Err(e) => println!("Could not change {}: {e}", p.display()),
        }
    }
    println!("Done. Start RetroArch and a game, then run: kwezt-games status");
    Ok(())
}

fn cmd_status(ctx: &Ctx) -> Result<(), String> {
    match ra_cfg() {
        Some((p, c)) => {
            println!("RetroArch settings: {}", p.display());
            println!("  Network commands: {}", if c.network_commands { "on".to_string() } else { "OFF (run kwezt-games setup)".to_string() });
            if c.hardcore {
                println!("  RetroAchievements hardcore mode is on: Kwezt will only show banners.");
            }
        }
        None => println!("RetroArch settings: not found (is RetroArch installed?)"),
    }
    let ra = ctx.ra()?;
    let version = ra.version().map_err(|e| e.to_string())?;
    println!("RetroArch {version} is answering.");
    match ra.status().map_err(|e| e.to_string())? {
        Status::NoGame => println!("No game running."),
        Status::Running { paused, system, game, crc32 } => {
            println!("Game: {game} ({system}){}{}", crc32.as_ref().map(|c| format!(", crc32 {c}")).unwrap_or_default(), if paused { ", paused" } else { "" });
            let packs = ctx.packs();
            match boons::for_game(&packs, &game, crc32.as_deref()) {
                Some(pack) => {
                    println!("Boon pack: {} ({} boons, see kwezt-games boons)", pack.game, pack.boons.len());
                    if let Some(p) = pack.boons.first().and_then(|b| b.pokes().ok()).and_then(|p| p.into_iter().next()) {
                        match ra.read_memory(p.address, 1).map_err(|e| e.to_string())? {
                            Ok(_) => println!("Memory boons work with this emulator core."),
                            Err(e) => println!("Memory boons will not work here: {e}."),
                        }
                    }
                }
                None => println!("No boon pack for this game (packs go in {}).", ctx.boons_dir().display()),
            }
        }
    }
    if let Some(b) = safety() {
        println!("Pauses and boons are off right now: {b}.");
    }
    let b = balance(&ctx.ledger.events().map_err(|e| e.to_string())?);
    println!("Favor {}   Debt {}", b.favor, b.debt);
    Ok(())
}

fn cmd_boons(ctx: &Ctx) -> Result<(), String> {
    let ra = ctx.ra()?;
    let (game, crc) = running(&ra)?;
    let packs = ctx.packs();
    let pack = boons::for_game(&packs, &game, crc.as_deref()).ok_or_else(|| format!("no boon pack matches {game} (crc32 {})", crc.unwrap_or_default()))?;
    let favor = balance(&ctx.ledger.events().map_err(|e| e.to_string())?).favor;
    println!("Boons for {} (you have {favor} Favor):", pack.game);
    for b in &pack.boons {
        let hold = if b.hold_secs > 0 { format!(", lasts {} s", b.hold_secs) } else { String::new() };
        println!("  {:<12} {:>5} Favor  {}{hold}", b.id, b.cost, b.name);
    }
    println!("Buy one with: kwezt-games buy <name in the first column>");
    Ok(())
}

fn write_all(ra: &RetroArch, pokes: &[boons::Poke]) -> Result<(), String> {
    for p in pokes {
        ra.write_memory(p.address, &p.bytes).map_err(|e| e.to_string())?.map_err(|e| format!("{e} (address {:x})", p.address))?;
    }
    Ok(())
}

fn cmd_buy(ctx: &Ctx, which: &str) -> Result<(), String> {
    if which.is_empty() {
        return Err("name the boon, e.g. kwezt-games buy lives (see kwezt-games boons)".into());
    }
    let ra = ctx.ra()?;
    let (game, crc) = running(&ra)?;
    let packs = ctx.packs();
    let pack = boons::for_game(&packs, &game, crc.as_deref()).ok_or_else(|| format!("no boon pack matches {game}"))?;
    let boon = pack
        .boons
        .iter()
        .find(|b| b.id.eq_ignore_ascii_case(which) || b.name.eq_ignore_ascii_case(which))
        .ok_or_else(|| format!("{} has no boon called {which} (see kwezt-games boons)", pack.game))?;
    if let Some(b) = safety() {
        return Err(format!("no boons right now: {b}"));
    }
    let favor = balance(&ctx.ledger.events().map_err(|e| e.to_string())?).favor;
    if boon.cost > favor {
        return Err(format!("not enough Favor: {} costs {}, you have {favor}", boon.name, boon.cost));
    }
    let pokes = boon.pokes()?;
    // Apply first; Favor is only spent if the game took it.
    write_all(&ra, &pokes)?;
    ctx.ledger
        .append(&Event::new(&ctx.cfg.device_id, EventKind::FavorSpent { amount: boon.cost, reason: format!("Boon: {} ({})", boon.name, pack.game) }))
        .map_err(|e| e.to_string())?;
    let _ = ra.show_message(&format!("Boon: {}  -{} Favor", boon.name, boon.cost));
    println!("Boon applied: {}  -{} Favor (left: {})", boon.name, boon.cost, favor - boon.cost);
    if boon.hold_secs > 0 {
        println!("Holding it for {} s; keep this window open.", boon.hold_secs);
        let end = Instant::now() + Duration::from_secs(boon.hold_secs.into());
        let mut last_check = Instant::now();
        while Instant::now() < end {
            sleep(Duration::from_millis(250));
            if last_check.elapsed() >= Duration::from_secs(2) {
                last_check = Instant::now();
                if running(&ra).map(|(g, c)| (g, c) != (game.clone(), crc.clone())).unwrap_or(true) {
                    println!("The game changed or closed; boon ended early.");
                    return Ok(());
                }
            }
            if write_all(&ra, &pokes).is_err() {
                println!("The game stopped taking the boon; ended early.");
                return Ok(());
            }
        }
        let _ = ra.show_message(&format!("Boon ended: {}", boon.name));
        println!("Boon ended.");
    }
    Ok(())
}

fn cmd_peek(ctx: &Ctx, args: &[String]) -> Result<(), String> {
    let addr = args.first().and_then(|a| u32::from_str_radix(a.trim_start_matches("0x"), 16).ok()).ok_or("give a hex address, e.g. kwezt-games peek C000 16")?;
    let n: usize = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(16).clamp(1, 256);
    let bytes = ctx.ra()?.read_memory(addr, n).map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    for (i, chunk) in bytes.chunks(16).enumerate() {
        let hex: Vec<String> = chunk.iter().map(|b| format!("{b:02X}")).collect();
        println!("{:06X}  {}", addr as usize + i * 16, hex.join(" "));
    }
    Ok(())
}

/// What the watcher reacts to in one round.
#[derive(Debug, Default, PartialEq)]
struct Round {
    banners: Vec<String>,
    /// Graded misses this round (they pause the game).
    punished: u64,
}

/// Turns new ledger events into banners and a bane. Only recent events count, so syncing a
/// week of phone history does not replay a week of banners.
fn react(new: &[&Event], now_ms: i64) -> Round {
    const RECENT_MS: i64 = 10 * 60 * 1000;
    let mut r = Round::default();
    let mut missed = Vec::new();
    let mut missed_debt = 0;
    for e in new.iter().filter(|e| now_ms - e.at_ms <= RECENT_MS) {
        match &e.kind {
            EventKind::TaskDone { title, favor: 0, grade, .. } if grade == "achievement" => r.banners.push(format!("Bonus! {title} (daily bonus limit reached)")),
            EventKind::TaskDone { title, favor, grade, .. } if grade == "achievement" => r.banners.push(format!("Bonus! {title}  +{favor} Favor")),
            EventKind::TaskDone { title, favor, .. } => r.banners.push(format!("Quest complete! {title}  +{favor} Favor")),
            EventKind::TaskMissed { title, debt, .. } if *debt > 0 => {
                missed.push(title.clone());
                missed_debt += debt;
                r.punished += 1;
            }
            EventKind::TaskMissed { title, .. } => r.banners.push(format!("Missed: {title} (no Debt, untagged)")),
            _ => {}
        }
    }
    match missed.len() {
        0 => {}
        1 => r.banners.push(format!("Bane! Missed {}  +{missed_debt} Debt", missed[0])),
        n => r.banners.push(format!("Bane! {n} quests missed  +{missed_debt} Debt")),
    }
    r
}

/// Where `watch` reports. With `--feed` (used by the desktop overlay) stdout carries one JSON
/// object per line and the human messages go to stderr.
struct Out {
    feed: bool,
    /// `watch --overlay`: the overlay program, started only while a banner shows (no window
    /// over the game otherwise). None also when the program is missing: then desktop notifications.
    overlay: Option<Option<PathBuf>>,
    child: std::cell::RefCell<Option<std::process::Child>>,
}

impl Out {
    fn say(&self, msg: &str) {
        if self.feed {
            // Never panic if the overlay closed its side of the pipe.
            let _ = writeln!(std::io::stderr(), "{msg}");
        } else {
            println!("{msg}");
        }
    }

    fn emit(&self, v: serde_json::Value) {
        if self.feed {
            let mut o = std::io::stdout();
            let _ = writeln!(o, "{v}");
            let _ = o.flush();
        }
    }

    /// Collects a finished banner window, so no dead process lingers.
    fn reap(&self) {
        let mut c = self.child.borrow_mut();
        if c.as_mut().is_some_and(|ch| !matches!(ch.try_wait(), Ok(None))) {
            *c = None;
        }
    }

    /// Shows banners over the desktop: one short-lived overlay window for the whole round.
    fn show_overlay(&self, banners: &[(String, &'static str)], b: &kwezt_core::ledger::Balance) {
        let Some(exe) = &self.overlay else { return };
        if banners.is_empty() {
            return;
        }
        let Some(exe) = exe else {
            for (text, _) in banners {
                notify("Kwezt", text);
            }
            return;
        };
        // Wait for the previous banners to finish, so two windows never stack.
        if let Some(mut c) = self.child.borrow_mut().take() {
            let t = Instant::now();
            while t.elapsed() < Duration::from_secs(30) && matches!(c.try_wait(), Ok(None)) {
                sleep(Duration::from_millis(200));
            }
        }
        let list: Vec<_> = banners.iter().map(|(t, k)| serde_json::json!({"text": t, "kind": k})).collect();
        let msg = serde_json::json!({"banners": list, "favor": b.favor, "debt": b.debt, "playtime_secs": b.playtime_secs});
        let hex: String = msg.to_string().bytes().map(|x| format!("{x:02x}")).collect();
        match background(Command::new(exe).args(["--", "--show", &hex])).spawn() {
            Ok(c) => *self.child.borrow_mut() = Some(c),
            Err(e) => {
                self.say(&format!("Could not start the overlay ({e}); using a notification."));
                for (text, _) in banners {
                    notify("Kwezt", text);
                }
            }
        }
    }

    fn hud(&self, b: &kwezt_core::ledger::Balance, game: Option<&str>) {
        self.emit(serde_json::json!({"type": "hud", "favor": b.favor, "debt": b.debt, "playtime_secs": b.playtime_secs, "game": game}));
    }
}

/// Banner kind for the overlay's colours, from the banner's first word.
fn banner_kind(text: &str) -> &'static str {
    if text.starts_with("Quest complete") {
        "done"
    } else if text.starts_with("Bonus") {
        "bonus"
    } else if text.starts_with("Bane") {
        "bane"
    } else if text.starts_with("Missed") {
        "missed"
    } else {
        "info"
    }
}

/// What the always-on HUD shows (`hud.json`), also handed to game mods as `kwezt_state.json`.
fn hud_state(events: &[Event], rules: &GateRules) -> serde_json::Value {
    let b = balance(events);
    let today = chrono::Local::now().date_naive();
    let tasks = kwezt_core::items::tasks(events);
    let focus: Vec<serde_json::Value> = kwezt_core::items::focus(&tasks, today)
        .into_iter()
        .take(3)
        .map(|f| serde_json::json!({"title": f.title, "urgency": format!("{:?}", f.urgency).to_lowercase(), "time": f.time.map(|t| t.format("%H:%M").to_string())}))
        .collect();
    let locked = match gate::decide(&b, rules) {
        Decision::Block(why) => Some(why.to_string()),
        Decision::Allow { .. } => None,
    };
    // Buffs from the rewards rules: today's Bounty task, the running combo, cards in play, level.
    use kwezt_core::rewards;
    let now = kwezt_core::ledger::now_ms();
    let bounty = rewards::bounty(&tasks, events, today).and_then(|id| tasks.iter().find(|t| t.id == id)).map(|t| t.title.clone());
    let combo = rewards::combo_count(events, now);
    let combo_left_min = if combo > 0 {
        events.iter().rev().find(|e| matches!(e.kind, EventKind::TaskDone { favor, .. } if favor > 0) && !e.id.contains('#')).map(|e| ((e.at_ms + rewards::COMBO_WINDOW_MS - now).max(0) + 59_999) / 60_000)
    } else {
        None
    };
    let level = rewards::level_for(b.xp);
    let v = serde_json::json!({"favor": b.favor, "debt": b.debt, "debt_limit": rules.debt_limit, "playtime_secs": b.playtime_secs,
        "playtime_mode": rules.mode == GateMode::Playtime, "locked": locked, "tasks": focus,
        "bounty": bounty, "combo": combo, "combo_next_pct": (10 * combo).min(50), "combo_left_min": combo_left_min,
        "momentum": rewards::charges(events, "momentum"), "double": rewards::charges(events, "double"),
        "level": level, "level_title": rewards::level_title(level), "level_floor": rewards::level_floor(level), "level_next": rewards::level_floor(level + 1), "xp": b.xp});
    v
}

/// Writes the HUD's state file (only when it changed) and each mod bridge's `kwezt_state.json`.
fn write_hud(path: Option<&Path>, bridges: &[kwezt_core::bridge::Pack], events: &[Event], rules: &GateRules) {
    if path.is_none() && bridges.is_empty() {
        return;
    }
    let v = hud_state(events, rules);
    for p in bridges {
        let _ = kwezt_core::bridge::write_state(p, &v, kwezt_core::ledger::now_ms());
    }
    let Some(path) = path else { return };
    let text = v.to_string();
    if std::fs::read_to_string(path).ok().as_deref() != Some(text.as_str()) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, &text).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

/// Size and modification time of the ledger file: a cheap "did anything change?" check.
fn ledger_stamp(path: &std::path::Path) -> Option<(u64, std::time::SystemTime)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

fn cmd_watch(ctx: &Ctx, feed: bool, overlay: bool) -> Result<(), String> {
    let out = Out { feed, overlay: overlay.then(|| overlay_path().ok()), child: Default::default() };
    out.say("Watching for finished and missed quests. Leave this open; Ctrl+C stops it.");
    out.say(&format!("Ledger: {}", ctx.ledger.path.display()));
    let start = ctx.ledger.events().map_err(|e| e.to_string())?;
    let mut seen: HashSet<String> = start.iter().map(|e| e.id.clone()).collect();
    let mut last_balance = balance(&start);
    let mut shop = games_shop::ShopBoons::new(&start);
    let mut logs = games_logs::Watcher::new();
    out.hud(&last_balance, None);
    let mut last_game: Option<String> = None;
    let mut connected = None;
    let mut last_status = Instant::now() - Duration::from_secs(60);
    let mut last_ra = Instant::now() - Duration::from_secs(3600);
    let mut last_steam = Instant::now() - Duration::from_secs(3600);
    // The ledger is only read again when its size or time stamp changed, so an idle watcher
    // costs next to nothing even with years of history.
    let mut stamp = ledger_stamp(&ctx.ledger.path);
    // Block list guard (programs kept from starting while games are locked).
    let list_path = ctx.dir.join("blocklist.json");
    let mut list_stamp = None;
    let mut list = blocklist::BlockList::default();
    let mut guard = blocklist::Guard::default();
    let mut last_guard = Instant::now() - Duration::from_secs(60);
    let mut last_running_note = Instant::now() - Duration::from_secs(3600);
    // HUD: a state file the overlay's HUD window reads, plus that window's process.
    let hud_path = ctx.dir.join("hud.json");
    let mut last_hud = Instant::now() - Duration::from_secs(3600);
    let mut hud_child: Option<std::process::Child> = None;
    let mut hud_started = Instant::now() - Duration::from_secs(3600);
    loop {
        if let Some(m) = shop.publish(ctx) {
            out.say(&m);
        }
        // Game logs (Minecraft and others): banners and nudges at natural breaks.
        let log_banners = logs.tick(ctx);
        if !log_banners.is_empty() {
            for (text, _) in &log_banners {
                out.say(text);
            }
            let shown: Vec<(String, &str)> = log_banners.iter().map(|(t, k)| (t.clone(), *k)).collect();
            out.show_overlay(&shown, &last_balance);
        }
        if shop.holding() {
            if let Ok(ra) = ctx.ra() {
                shop.tick_holds(&ra, last_game.is_some());
            }
        }
        if last_guard.elapsed() >= Duration::from_secs(2) {
            last_guard = Instant::now();
            let ls = ledger_stamp(&list_path);
            if ls != list_stamp {
                list_stamp = ls;
                list = blocklist::BlockList::load(&list_path).unwrap_or_default();
            }
            if !list.entries.is_empty() {
                let lock = match gate::decide(&last_balance, &ctx.settings.gate) {
                    Decision::Block(why) => Some(why.to_string()),
                    Decision::Allow { .. } => None,
                };
                let v = guard.check(&blocklist::processes(), &list, lock.is_some());
                let why = lock.unwrap_or_default();
                for (pid, name) in &v.stop {
                    blocklist::stop(*pid);
                    let text = format!("Locked: {name} cannot start. {why}");
                    out.say(&text);
                    notify("Kwezt: games locked", &text);
                    out.show_overlay(&[(format!("Locked! {name} cannot start right now"), "bane")], &last_balance);
                }
                if !v.running.is_empty() && last_running_note.elapsed() >= Duration::from_secs(300) {
                    last_running_note = Instant::now();
                    notify("Kwezt: games locked", &format!("{} still running. Games are locked now: save and finish soon. {why}", v.running.join(", ")));
                }
            }
        }
        // HUD and game mods' state files: every minute (so a mod sees Kwezt is still running) and
        // whenever the ledger changes (below).
        if last_hud.elapsed() >= Duration::from_secs(60) {
            last_hud = Instant::now();
            let bridges = games_bridge::packs(ctx);
            if ctx.settings.hud || !bridges.is_empty() {
                write_hud(ctx.settings.hud.then_some(hud_path.as_path()), &bridges, &ctx.ledger.events().unwrap_or_default(), &ctx.settings.gate);
            }
        }
        if ctx.settings.hud {
            let alive = hud_child.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)));
            if !alive && hud_started.elapsed() >= Duration::from_secs(30) {
                hud_started = Instant::now();
                hud_child = overlay_path().ok().and_then(|exe| background(Command::new(exe).args(["--", "--hud", &hud_path.to_string_lossy()])).spawn().ok());
            }
        }
        if last_steam.elapsed() >= Duration::from_secs(600) {
            last_steam = Instant::now();
            if ctx.settings.achievements.test_mode && load_steam(&ctx.dir).is_some() {
                if let Err(e) = steam_pull(ctx) {
                    out.say(&format!("Steam: {e}"));
                }
            }
        }
        // Achievements pay nothing unless test mode is on (Favor only comes from tasks and habits).
        // RetroAchievements (every 5 min, when linked): new unlocks land in the ledger and get a
        // banner below like any other event.
        if last_ra.elapsed() >= Duration::from_secs(300) {
            last_ra = Instant::now();
            if ctx.settings.achievements.test_mode && load_ra(&ctx.dir).is_some() {
                if let Err(e) = ra_pull(ctx) {
                    out.say(&format!("RetroAchievements: {e}"));
                }
            }
        }
        // Who is playing what (every 3 s): greet a newly started game once.
        if last_status.elapsed() >= Duration::from_secs(3) {
            last_status = Instant::now();
            let ra = ctx.ra()?;
            let st = ra.status().ok();
            let now_connected = st.is_some();
            if connected != Some(now_connected) {
                out.say(if now_connected { "RetroArch connected." } else { "Waiting for RetroArch (with network commands on)..." });
                connected = Some(now_connected);
            }
            let game = match &st {
                Some(Status::Running { game, .. }) => Some(game.clone()),
                _ => None,
            };
            // Console boons (PC games): typed once their game is the window in front.
            if shop.has_pending() {
                let said = shop.apply_console(ctx);
                for (t, _) in &said {
                    out.say(t);
                }
                if !said.is_empty() {
                    out.show_overlay(&said.iter().map(|(t, k)| (t.clone(), *k)).collect::<Vec<_>>(), &last_balance);
                }
            }
            // Mod bridges (Luanti, Balatro, ...): boons go to the game's mod through a file.
            let said = shop.apply_bridge(ctx);
            for (t, _) in &said {
                out.say(t);
            }
            if !said.is_empty() {
                out.show_overlay(&said.iter().map(|(t, k)| (t.clone(), *k)).collect::<Vec<_>>(), &last_balance);
            }
            // Boons bought in the app's shop (on any device) happen once their game runs.
            if let Some(Status::Running { game, crc32, .. }) = &st {
                if shop.has_pending() {
                    for m in shop.apply(ctx, &ra, game, crc32.as_deref()) {
                        out.say(&m);
                    }
                }
            }
            if game != last_game {
                let b = balance(&ctx.ledger.events().unwrap_or_default());
                if let Some(g) = &game {
                    out.say(&format!("Game started: {g}"));
                    if ctx.settings.banners {
                        let _ = ra.show_message(&format!("Kwezt: {} Favor, {} Debt", b.favor, b.debt));
                    }
                }
                out.hud(&b, game.as_deref());
            }
            last_game = game;
        }

        out.reap();
        let now_stamp = ledger_stamp(&ctx.ledger.path);
        if now_stamp == stamp {
            sleep(Duration::from_secs(1));
            continue;
        }
        stamp = now_stamp;
        let events = ctx.ledger.events().unwrap_or_default();
        shop.refresh(&events);
        write_hud(ctx.settings.hud.then_some(hud_path.as_path()), &games_bridge::packs(ctx), &events, &ctx.settings.gate);
        let new: Vec<&Event> = events.iter().filter(|e| !seen.contains(&e.id)).collect();
        if !new.is_empty() {
            let round = react(&new, kwezt_core::ledger::now_ms());
            for e in &new {
                seen.insert(e.id.clone());
            }
            let b = balance(&events);
            if b != last_balance {
                out.hud(&b, last_game.as_deref());
                last_balance = b;
            }
            let ra = ctx.ra()?;
            if ctx.settings.banners {
                let mut desktop = Vec::new();
                for (i, text) in round.banners.iter().enumerate() {
                    out.say(text);
                    // Only try RetroArch while a game runs there; otherwise the desktop shows it.
                    let in_game = last_game.is_some() && ra.show_message(text).is_ok();
                    out.emit(serde_json::json!({"type": "banner", "kind": banner_kind(text), "text": text, "in_retroarch": in_game}));
                    if in_game {
                        if i + 1 < round.banners.len() {
                            sleep(Duration::from_millis(2500)); // let each banner be read
                        }
                    } else {
                        desktop.push((text.clone(), banner_kind(text)));
                    }
                }
                out.show_overlay(&desktop, &last_balance);
            }
            if round.punished > 0 && ctx.settings.pause_on_miss_secs > 0 {
                let secs = (ctx.settings.pause_on_miss_secs * round.punished).min(ctx.settings.pause_max_secs.max(1));
                if matches!(ra.status(), Ok(Status::Running { .. })) {
                    out.say(&format!("Pausing the game for {secs} s."));
                    let _ = pause_for(&ra, secs);
                }
            }
        }
        sleep(Duration::from_secs(1));
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let rest = &args[args.len().min(1)..];
    match cmd {
        "help" | "-h" | "--help" => {
            print!("{HELP}");
            return Ok(());
        }
        "setup" => return cmd_setup(),
        _ => {}
    }
    let dir = data_dir();
    let ctx = Ctx { cfg: load_config(&dir)?, settings: load_settings(&dir)?, ledger: Ledger::new(dir.join("events.jsonl")), dir };
    match cmd {
        "status" => cmd_status(&ctx),
        "watch" => cmd_watch(&ctx, rest.iter().any(|a| a == "--feed"), rest.iter().any(|a| a == "--overlay")),
        "say" => {
            let text = rest.join(" ");
            if text.trim().is_empty() {
                return Err("type the text, e.g. kwezt-games say \"Hello from Kwezt\"".into());
            }
            let ra = ctx.ra()?;
            ra.version().map_err(|e| e.to_string())?; // make sure someone is listening
            ra.show_message(&text).map_err(|e| e.to_string())?;
            println!("Banner sent.");
            Ok(())
        }
        "pause" => {
            let secs: u64 = rest.first().and_then(|a| a.parse().ok()).unwrap_or(5).clamp(1, 600);
            let ra = ctx.ra()?;
            let _ = ra.show_message(&format!("Bane! Paused for {secs} s"));
            if pause_for(&ra, secs)? {
                println!("Paused for {secs} s, then resumed.");
            }
            Ok(())
        }
        "boons" => cmd_boons(&ctx),
        "buy" => cmd_buy(&ctx, &rest.join(" ")),
        "peek" => cmd_peek(&ctx, rest),
        "find" => games_find::cmd_find(&ctx, rest),
        "logs" => games_logs::cmd_logs(&ctx, rest),
        "console" => games_console::cmd_console(&ctx, rest),
        "bridge" => games_bridge::cmd_bridge(&ctx, rest),
        "playtime" => cmd_playtime(&ctx, rest),
        "overlay" => cmd_overlay(rest),
        "start" => cmd_overlay(&["start".to_string()]),
        "stop" => cmd_overlay(&["stop".to_string()]),
        "autostart" => cmd_overlay(&[vec!["autostart".to_string()], rest.to_vec()].concat()),
        "block" => cmd_block(&ctx, rest),
        "hud" => cmd_hud(&ctx, rest),
        "steam" | "ra" if !ctx.settings.achievements.test_mode => Err(ACHIEVEMENTS_OFF.into()),
        "steam" => match rest.first().map(String::as_str) {
            Some("connect") => {
                let (id, key) = match (rest.get(1), rest.get(2)) {
                    (Some(i), Some(k)) if i.len() == 17 && i.chars().all(|c| c.is_ascii_digit()) => (i.clone(), k.clone()),
                    _ => return Err("use: kwezt-games steam connect <your 17-digit SteamID> <Web API key>".into()),
                };
                let games = achievements::parse_steam_recent(&http_get(&achievements::steam_recent_url(&id, &key))?)?;
                save_steam(&ctx.dir, &SteamLink { steamid: id, key, since_ms: kwezt_core::ledger::now_ms() })?;
                println!("Linked Steam ({} game(s) played in the last two weeks). Test mode: new achievements pay {} Favor each (max {} a day with RetroAchievements).",
                    games.len(), ctx.settings.achievements.steam_favor, ctx.settings.achievements.daily_cap);
                Ok(())
            }
            Some("pull") => {
                if steam_pull(&ctx)? == 0 {
                    println!("No new achievements.");
                }
                Ok(())
            }
            _ => Err("use: kwezt-games steam connect <SteamID> <key>, or kwezt-games steam pull".into()),
        },
        "ra" => match rest.first().map(String::as_str) {
            Some("connect") => {
                let (user, key) = match (rest.get(1), rest.get(2)) {
                    (Some(u), Some(k)) => (u.clone(), k.clone()),
                    _ => return Err("use: kwezt-games ra connect <your RetroAchievements user name> <web API key>".into()),
                };
                // Check the key works before saving it.
                let body = http_get(&achievements::ra_url(&user, &key, 1))?;
                achievements::parse_ra(&body)?;
                save_ra(&ctx.dir, &RaLink { user: user.clone(), key, since_ms: kwezt_core::ledger::now_ms() })?;
                println!("Linked RetroAchievements as {user}. Test mode: unlocks from now on pay a Favor bonus (max {} a day).", ctx.settings.achievements.daily_cap);
                println!("kwezt-games watch checks every 5 minutes; kwezt-games ra pull checks now.");
                Ok(())
            }
            Some("pull") => {
                let n = ra_pull(&ctx)?;
                if n == 0 {
                    println!("No new achievements.");
                }
                Ok(())
            }
            _ => Err("use: kwezt-games ra connect <user> <key>, or kwezt-games ra pull".into()),
        },
        "steam-line" => {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            println!("Paste this into Steam > right-click the game > Properties > Launch Options:");
            println!();
            println!("\"{}\" gate -- %command%", exe.display());
            println!();
            println!("Lutris (Configure > System options > Command prefix) and Heroic (Settings > Wrapper)");
            println!("take the same thing without %command%: \"{}\" gate --", exe.display());
            Ok(())
        }
        "where" => {
            println!("Data folder:  {}", ctx.dir.display());
            println!("Boon packs:   {}", ctx.boons_dir().display());
            println!("Settings:     {} (optional)", ctx.dir.join("games.json").display());
            match ra_cfg() {
                Some((p, _)) => println!("RetroArch:    {}", p.display()),
                None => println!("RetroArch:    settings not found"),
            }
            Ok(())
        }
        other => Err(format!("unknown command '{other}'. Run kwezt-games help")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("gate") {
        return match run_gate(&args[1..]) {
            Ok(code) => code,
            Err(e) => {
                eprintln!("kwezt-games: {e}");
                notify("Kwezt gate", &e);
                ExitCode::FAILURE
            }
        };
    }
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("kwezt-games: {e}");
            ExitCode::FAILURE
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Desktop overlay (a separate Godot program next to kwezt-games).

const OVERLAY_EXE: &str = if cfg!(windows) { "KweztOverlay.exe" } else { "kwezt-overlay.x86_64" };

fn overlay_path() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let p = exe.with_file_name(OVERLAY_EXE);
    if p.is_file() {
        Ok(p)
    } else {
        Err(format!("{OVERLAY_EXE} not found next to kwezt-games ({}). Download the overlay from the release and put it there.", p.display()))
    }
}

/// A command that runs in the background: no console window on Windows, no terminal attached.
fn background(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW | DETACHED_PROCESS
        cmd.creation_flags(0x0800_0000 | 0x0000_0008);
    }
    #[cfg(unix)]
    {
        // Own process group: closing the terminal does not stop it.
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
}

/// The background watcher that `overlay start` runs, remembered by its process id.
fn watcher_pid_file() -> PathBuf {
    data_dir().join("overlay.pid")
}

fn watcher_pid() -> Option<u32> {
    let pid: u32 = std::fs::read_to_string(watcher_pid_file()).ok()?.trim().parse().ok()?;
    let alive = if cfg!(windows) {
        Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains("kwezt-games"))
            .unwrap_or(false)
    } else {
        std::fs::read(format!("/proc/{pid}/cmdline")).map(|c| String::from_utf8_lossy(&c).contains("kwezt-games")).unwrap_or(false)
    };
    alive.then_some(pid)
}

fn kill_pid(pid: u32) {
    if cfg!(windows) {
        let _ = Command::new("taskkill").args(["/PID", &pid.to_string(), "/F"]).output();
    } else {
        let _ = Command::new("kill").arg(pid.to_string()).status();
    }
}

/// Linux: processes whose program is the overlay.
fn overlay_pids() -> impl Iterator<Item = u32> {
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| {
        let pid: u32 = e.file_name().to_str()?.parse().ok()?;
        let cmd = std::fs::read(e.path().join("cmdline")).ok()?;
        let first = cmd.split(|b| *b == 0).next()?;
        String::from_utf8_lossy(first).ends_with(OVERLAY_EXE).then_some(pid)
    })
}

/// Sets one top-level value in games.json, keeping everything else in it.
fn set_setting(dir: &Path, key: &str, value: serde_json::Value) -> Result<(), String> {
    let path = dir.join("games.json");
    let mut v: serde_json::Value = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| serde_json::json!({}));
    if !v.is_object() {
        v = serde_json::json!({});
    }
    v[key] = value;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())
}

/// `hud on|off`: the always-on-top corner HUD. Restarts the background helper if it runs.
fn cmd_hud(ctx: &Ctx, args: &[String]) -> Result<(), String> {
    let on = match args.first().map(String::as_str) {
        Some("on") => true,
        Some("off") => false,
        _ => return Err("use: kwezt-games hud on (or off)".into()),
    };
    set_setting(&ctx.dir, "hud", serde_json::json!(on))?;
    let running = watcher_pid().is_some();
    if running {
        cmd_overlay(&["stop".to_string()])?;
    }
    if on || running {
        cmd_overlay(&["start".to_string()])?;
    }
    println!(
        "{}",
        if on { "HUD on: Favor, Debt, the game lock and your most urgent tasks stay in the top-right corner, on top of everything; clicks go through it." } else { "HUD off." }
    );
    Ok(())
}

/// `block scan|list|add|remove`: the programs kept from starting while games are locked.
fn cmd_block(ctx: &Ctx, args: &[String]) -> Result<(), String> {
    let path = ctx.dir.join("blocklist.json");
    let mut list = blocklist::BlockList::load(&path)?;
    let found = || blocklist::detect();
    let pick = |words: &[String], found: &[blocklist::Entry]| -> Vec<blocklist::Entry> {
        if words.iter().any(|w| w == "all") {
            return found.to_vec();
        }
        found
            .iter()
            .enumerate()
            .filter(|(i, e)| words.iter().any(|w| *w == (i + 1).to_string() || e.id == *w || e.id == format!("steam:{w}") || e.name.eq_ignore_ascii_case(w)))
            .map(|(_, e)| e.clone())
            .collect()
    };
    match args.first().map(String::as_str).unwrap_or("list") {
        "scan" => {
            let found = found();
            if found.is_empty() {
                println!("No games found (Steam, or apps whose launcher says they are games).");
                return Ok(());
            }
            println!("Programs that look like games (nothing is blocked until you add it):");
            for (i, e) in found.iter().enumerate() {
                println!("  {:>3}. {} {}", i + 1, if list.has(&e.id) { "[on list]" } else { "[ ]      " }, e.name);
            }
            let new: Vec<_> = found.iter().filter(|e| !list.has(&e.id)).cloned().collect();
            if new.is_empty() {
                println!("All of them are on the block list already.");
                return Ok(());
            }
            println!();
            println!("While games are locked, programs on the block list cannot start (Steam included, if it is on it).");
            println!("A program that is already running when the lock begins is never closed; you only get reminders.");
            if std::io::stdin().is_terminal() {
                print!("Add all {} new ones now? Type yes, or no to pick them yourself: ", new.len());
                let _ = std::io::stdout().flush();
                let mut line = String::new();
                std::io::stdin().read_line(&mut line).map_err(|e| e.to_string())?;
                if line.trim().eq_ignore_ascii_case("yes") {
                    let n = list.add(new);
                    list.save(&path)?;
                    println!("Added {n}. They are blocked whenever games are locked (needs the background helper: kwezt-games start).");
                    return Ok(());
                }
            }
            println!("Add some with: kwezt-games block add 1 3 5   (or: kwezt-games block add all)");
            Ok(())
        }
        "add" => {
            let words = &args[1..];
            if words.is_empty() {
                return Err("use: kwezt-games block add <numbers from block scan> | all | <program name>".into());
            }
            let mut chosen = pick(words, &found());
            // A program by name that is not detected: block it by its file name.
            for w in words.iter().filter(|w| *w != "all" && w.parse::<usize>().is_err()) {
                if !chosen.iter().any(|e| e.name.eq_ignore_ascii_case(w) || e.id.ends_with(w.as_str())) {
                    chosen.push(blocklist::Entry { id: format!("custom:{w}"), name: w.clone(), exe_names: vec![w.clone()], cmd_contains: vec![] });
                }
            }
            let n = list.add(chosen);
            list.save(&path)?;
            println!("Added {n} to the block list ({} in total). Check it with: kwezt-games block list", list.entries.len());
            if watcher_pid().is_none() {
                println!("The block list works while the background helper runs: kwezt-games start");
            }
            Ok(())
        }
        "remove" => {
            let words = &args[1..];
            let before = list.entries.len();
            let all = words.iter().any(|w| w == "all");
            let names: Vec<(usize, String)> = list.entries.iter().enumerate().map(|(i, e)| (i, e.id.clone())).collect();
            let entries = std::mem::take(&mut list.entries);
            list.entries = entries
                .into_iter()
                .zip(names)
                .filter(|(e, (i, _))| !(all || words.iter().any(|w| *w == (i + 1).to_string() || e.id == *w || e.name.eq_ignore_ascii_case(w))))
                .map(|(e, _)| e)
                .collect();
            list.save(&path)?;
            println!("Removed {}.", before - list.entries.len());
            Ok(())
        }
        "list" => {
            if list.entries.is_empty() {
                println!("The block list is empty. Find games with: kwezt-games block scan");
            } else {
                println!("Blocked while games are locked:");
                for (i, e) in list.entries.iter().enumerate() {
                    println!("  {:>3}. {}", i + 1, e.name);
                }
                println!("Remove with: kwezt-games block remove <number>");
            }
            Ok(())
        }
        _ => Err("use: kwezt-games block scan | list | add ... | remove ...".into()),
    }
}

fn cmd_overlay(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("start") | None => {
            if watcher_pid().is_some() {
                println!("The overlay is already on.");
                return Ok(());
            }
            let me = std::env::current_exe().map_err(|e| e.to_string())?;
            let child = background(Command::new(&me).args(["watch", "--overlay"])).spawn().map_err(|e| format!("could not start the watcher: {e}"))?;
            std::fs::create_dir_all(data_dir()).map_err(|e| e.to_string())?;
            std::fs::write(watcher_pid_file(), child.id().to_string()).map_err(|e| e.to_string())?;
            if overlay_path().is_err() {
                println!("{OVERLAY_EXE} is not next to kwezt-games, so banners come as desktop notifications.");
            }
            println!("Overlay on. Banners show over your games for a few seconds when something happens; no window stays on screen. Stop it with: kwezt-games overlay stop");
            Ok(())
        }
        Some("stop") => {
            if let Some(pid) = watcher_pid() {
                kill_pid(pid);
            }
            let _ = std::fs::remove_file(watcher_pid_file());
            if cfg!(windows) {
                let _ = Command::new("taskkill").args(["/IM", OVERLAY_EXE, "/F"]).output();
            } else {
                for pid in overlay_pids().collect::<Vec<_>>() {
                    kill_pid(pid);
                }
            }
            println!("Overlay stopped.");
            Ok(())
        }
        Some("autostart") => {
            let on = match args.get(1).map(String::as_str) {
                Some("on") => true,
                Some("off") => false,
                _ => return Err("use: kwezt-games overlay autostart on (or off)".into()),
            };
            if cfg!(windows) {
                let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
                let me = std::env::current_exe().map_err(|e| e.to_string())?;
                let ok = if on {
                    Command::new("reg").args(["add", key, "/v", "Kwezt", "/t", "REG_SZ", "/d", &format!("\"{}\" start", me.display()), "/f"]).output()
                } else {
                    Command::new("reg").args(["delete", key, "/v", "Kwezt", "/f"]).output()
                }
                .map(|o| o.status.success())
                .unwrap_or(false);
                println!("{}", if on && ok { "Kwezt will start in the background when you log in." } else if ok { "Kwezt will no longer start when you log in." } else { "Could not change the Windows start-up setting." });
                return Ok(());
            }
            let dir = dirs::config_dir().ok_or("no config folder")?.join("autostart");
            let file = dir.join("kwezt-overlay.desktop");
            if on {
                let me = std::env::current_exe().map_err(|e| e.to_string())?;
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let entry = format!(
                    "[Desktop Entry]\nType=Application\nName=Kwezt overlay\nComment=Kwezt banners over games\nExec=\"{}\" start\nX-GNOME-Autostart-enabled=true\nNoDisplay=false\n",
                    me.display()
                );
                std::fs::write(&file, entry).map_err(|e| e.to_string())?;
                println!("The overlay will start when you log in ({}).", file.display());
            } else {
                let _ = std::fs::remove_file(&file);
                println!("The overlay will no longer start when you log in.");
            }
            Ok(())
        }
        _ => Err("use: kwezt-games overlay start | stop | autostart on|off".into()),
    }
}

// ---------------------------------------------------------------------------------------------
// RetroAchievements.

#[derive(Serialize, Deserialize)]
struct RaLink {
    user: String,
    key: String,
    /// Only unlocks after this time count (when linked, then the last pull).
    since_ms: i64,
}

fn ra_path(dir: &Path) -> PathBuf {
    dir.join("retroachievements.json")
}

fn load_ra(dir: &Path) -> Option<RaLink> {
    serde_json::from_str(&std::fs::read_to_string(ra_path(dir)).ok()?).ok()
}

/// Saved readable by this user only: the file holds the API key.
fn save_ra(dir: &Path, link: &RaLink) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = ra_path(dir);
    std::fs::write(&path, serde_json::to_string_pretty(link).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn http_get(url: &str) -> Result<String, String> {
    let steam = url.starts_with(achievements::STEAM_API);
    let service = if steam { "Steam" } else { "RetroAchievements" };
    // Tests point these at a local fake server.
    let mut url = url.to_string();
    if let Ok(base) = std::env::var("KWEZT_RA_BASE") {
        url = url.replacen("https://retroachievements.org", &base, 1);
    }
    if let Ok(base) = std::env::var("KWEZT_STEAM_BASE") {
        url = url.replacen(achievements::STEAM_API, &base, 1);
    }
    let resp = ureq::get(&url).timeout(Duration::from_secs(20)).call().map_err(|e| match e {
        ureq::Error::Status(401, _) | ureq::Error::Status(403, _) => {
            if steam {
                "Steam refused the key: check the key at steamcommunity.com/dev/apikey and your 17-digit SteamID".to_string()
            } else {
                "RetroAchievements refused the key: copy the Web API Key from your RetroAchievements settings page".to_string()
            }
        }
        ureq::Error::Status(code, _) => format!("{service} answered with error {code}"),
        other => format!("could not reach {service}: {other}"),
    })?;
    resp.into_string().map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------------------------
// Steam achievements.

#[derive(Serialize, Deserialize)]
struct SteamLink {
    steamid: String,
    key: String,
    since_ms: i64,
}

fn load_steam(dir: &Path) -> Option<SteamLink> {
    serde_json::from_str(&std::fs::read_to_string(dir.join("steam.json")).ok()?).ok()
}

fn save_steam(dir: &Path, link: &SteamLink) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join("steam.json");
    std::fs::write(&path, serde_json::to_string_pretty(link).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

const ACHIEVEMENTS_OFF: &str = "Achievement rewards are off: in Kwezt, Favor only comes from tasks and habits, never from gaming. \
For testing only, set \"achievements\": { \"test_mode\": true } in games.json.";

/// Checks the achievements of games played in the last two weeks. Returns how many were new.
fn steam_pull(ctx: &Ctx) -> Result<usize, String> {
    let mut link = load_steam(&ctx.dir).ok_or("Steam is not linked: kwezt-games steam connect <SteamID> <key>")?;
    let now = kwezt_core::ledger::now_ms();
    let games = achievements::parse_steam_recent(&http_get(&achievements::steam_recent_url(&link.steamid, &link.key))?)?;
    let mut unlocks = Vec::new();
    for (appid, _) in games.iter().take(20) {
        match http_get(&achievements::steam_achievements_url(&link.steamid, &link.key, *appid)) {
            Ok(body) => unlocks.extend(achievements::parse_steam_achievements(&body, *appid).unwrap_or_default()),
            // Games without achievements answer with an error status on some apps: skip them.
            Err(_) => continue,
        }
    }
    let existing = ctx.ledger.events().map_err(|e| e.to_string())?;
    let new = achievements::plan_steam(&unlocks, &existing, &ctx.cfg.device_id, &ctx.settings.achievements, link.since_ms - 60_000, now);
    for e in &new {
        ctx.ledger.append(e).map_err(|e| e.to_string())?;
        if let EventKind::TaskDone { title, favor, .. } = &e.kind {
            println!("{title}  +{favor} Favor");
        }
    }
    link.since_ms = link.since_ms.max(now - 24 * 3600 * 1000); // unlocks reported late still count for a day
    save_steam(&ctx.dir, &link)?;
    Ok(new.len())
}

/// Fetches unlocks since the last pull and pays them. Returns how many were new.
fn ra_pull(ctx: &Ctx) -> Result<usize, String> {
    let mut link = load_ra(&ctx.dir).ok_or("RetroAchievements is not linked: kwezt-games ra connect <user> <key>")?;
    let now = kwezt_core::ledger::now_ms();
    // Look back to the last pull (plus 5 min slack), at most a week.
    let minutes = (((now - link.since_ms).max(0) / 60_000) + 5).min(7 * 24 * 60) as u32;
    let unlocks = achievements::parse_ra(&http_get(&achievements::ra_url(&link.user, &link.key, minutes))?)?;
    let unlocks: Vec<_> = unlocks.into_iter().filter(|u| achievements_time(&u.date) >= link.since_ms - 60_000).collect();
    let existing = ctx.ledger.events().map_err(|e| e.to_string())?;
    let new = achievements::plan_ra(&unlocks, &existing, &ctx.cfg.device_id, &ctx.settings.achievements, now);
    for e in &new {
        ctx.ledger.append(e).map_err(|e| e.to_string())?;
        if let EventKind::TaskDone { title, favor, .. } = &e.kind {
            println!("{title}  +{favor} Favor");
        }
    }
    link.since_ms = now - 5 * 60_000;
    save_ra(&ctx.dir, &link)?;
    Ok(new.len())
}

fn achievements_time(date: &str) -> i64 {
    chrono::NaiveDateTime::parse_from_str(date, "%Y-%m-%d %H:%M:%S").map(|d| d.and_utc().timestamp_millis()).unwrap_or(i64::MAX)
}

// ---------------------------------------------------------------------------------------------
// Launcher gate and playtime.

fn cmd_playtime(ctx: &Ctx, args: &[String]) -> Result<(), String> {
    let rules = &ctx.settings.gate;
    let b = balance(&ctx.ledger.events().map_err(|e| e.to_string())?);
    if args.first().map(String::as_str) == Some("buy") {
        let minutes: i64 = args
            .get(1)
            .and_then(|a| a.parse().ok())
            .filter(|m| (1..=24 * 60).contains(m))
            .ok_or("give the minutes, e.g. kwezt-games playtime buy 30")?;
        let cost = gate::playtime_cost(minutes, rules);
        if cost > b.favor {
            return Err(format!("not enough Favor: {minutes} min costs {cost}, you have {}", b.favor));
        }
        ctx.ledger.append(&Event::new(&ctx.cfg.device_id, EventKind::PlaytimeBought { minutes, cost })).map_err(|e| e.to_string())?;
        println!("Bought {minutes} min of playtime for {cost} Favor. Playtime left: {}.", fmt_secs(b.playtime_secs + minutes * 60));
        return Ok(());
    }
    println!("Playtime left: {}   Favor {}   Debt {}", fmt_secs(b.playtime_secs), b.favor, b.debt);
    println!("Price: {} Favor per hour. Buy with: kwezt-games playtime buy <minutes>", rules.playtime_favor_per_hour);
    match rules.mode {
        GateMode::DebtOnly => println!(
            "Gate mode: debt_only (games start freely; they lock at {} Debt). For vouchers set \"gate\": {{ \"mode\": \"playtime\" }} in games.json.",
            rules.debt_limit
        ),
        GateMode::Playtime => println!("Gate mode: playtime (gated games need playtime; they lock at {} Debt).", rules.debt_limit),
    }
    Ok(())
}

fn fmt_secs(s: i64) -> String {
    let neg = if s < 0 { "-" } else { "" };
    let s = s.abs();
    if s >= 3600 {
        format!("{neg}{} h {:02} min", s / 3600, (s % 3600) / 60)
    } else {
        format!("{neg}{} min", (s + 59) / 60)
    }
}

fn have(cmd: &str) -> bool {
    std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join(cmd).is_file())).unwrap_or(false)
}

/// A desktop notification (never blocks). Falls back to the terminal.
fn notify(title: &str, text: &str) {
    let sent = have("notify-send")
        && Command::new("notify-send").args(["--app-name=Kwezt", title, text]).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    if !sent {
        eprintln!("{title}: {text}");
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Ui {
    Zenity,
    Text,
    None,
}

/// How to ask the player: zenity dialogs on a desktop (Steam starts games without a
/// terminal), a terminal prompt, or nothing (then a block is final). KWEZT_GATE_UI overrides.
fn gate_ui() -> Ui {
    match std::env::var("KWEZT_GATE_UI").as_deref() {
        Ok("zenity") => return Ui::Zenity,
        Ok("text") => return Ui::Text,
        Ok("none") => return Ui::None,
        _ => {}
    }
    let desktop = std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some();
    if desktop && have("zenity") {
        Ui::Zenity
    } else if std::io::stdin().is_terminal() {
        Ui::Text
    } else {
        Ui::None
    }
}

fn zenity(args: &[&str]) -> Option<String> {
    let out = Command::new("zenity").args(args).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Tells the player the game is locked. There is no override for games (the person's rule,
/// 2026-12-03): the only way in is to finish quests or pay off Debt.
fn show_locked(ui: Ui, why: &str) {
    match ui {
        Ui::Zenity => {
            let _ = zenity(&["--warning", "--title=Kwezt: games locked", "--width=420", &format!("--text={why}")]);
        }
        Ui::Text => eprintln!("{why}"),
        Ui::None => notify("Kwezt: game locked", why),
    }
}

/// A short name for the game: --name, Steam's app id, or the program's file name.
fn game_name(explicit: Option<&str>, cmd: &[String]) -> String {
    if let Some(n) = explicit {
        return n.to_string();
    }
    if let Ok(id) = std::env::var("SteamAppId") {
        if !id.is_empty() && id != "0" {
            return format!("Steam app {id}");
        }
    }
    cmd.iter()
        .rev()
        .find(|a| !a.starts_with('-') && (a.contains('/') || a.contains('\\')))
        .or(cmd.first())
        .map(|a| a.rsplit(['/', '\\']).next().unwrap_or(a).to_string())
        .unwrap_or_else(|| "game".into())
}

/// `gate check`: what would happen if a gated game started now, and why.
/// `gate mode debt_only|playtime`: switch the rule without editing games.json by hand.
fn gate_info(args: &[String]) -> Result<ExitCode, String> {
    let dir = data_dir();
    if args.first().map(String::as_str) == Some("mode") {
        let mode = match args.get(1).map(String::as_str) {
            Some("debt_only") => "debt_only",
            Some("playtime") => "playtime",
            _ => return Err("use: kwezt-games gate mode debt_only (games lock only at the Debt limit) or gate mode playtime (games need playtime bought with Favor)".into()),
        };
        let path = dir.join("games.json");
        let mut v: serde_json::Value = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| serde_json::json!({}));
        if !v.is_object() {
            v = serde_json::json!({});
        }
        if !v.get("gate").is_some_and(|g| g.is_object()) {
            v["gate"] = serde_json::json!({});
        }
        v["gate"]["mode"] = serde_json::json!(mode);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())?;
        println!("Gate mode is now {mode}.");
    }
    let ctx = Ctx { cfg: load_config(&dir)?, settings: load_settings(&dir)?, ledger: Ledger::new(dir.join("events.jsonl")), dir };
    let rules = &ctx.settings.gate;
    let b = balance(&ctx.ledger.events().map_err(|e| e.to_string())?);
    println!("You have {} Favor, {} Debt, {} of playtime.", b.favor, b.debt, fmt_secs(b.playtime_secs));
    match rules.mode {
        GateMode::DebtOnly => println!(
            "Rule (debt_only): games start freely and lock only when your Debt reaches {}. Favor does not cancel Debt: pay it off (kwezt pay 20 \"why\") or finish missed quests late.",
            rules.debt_limit
        ),
        GateMode::Playtime => println!(
            "Rule (playtime): games need playtime bought with Favor ({} Favor per hour), and lock at {} Debt.",
            rules.playtime_favor_per_hour, rules.debt_limit
        ),
    }
    match gate::decide(&b, rules) {
        Decision::Allow { .. } => println!("Right now a game started through the gate would START."),
        Decision::Block(why) => println!("Right now a game started through the gate would be LOCKED: {why}"),
    }
    println!("Only games started through the gate are checked (Steam: Launch Options, see kwezt-games steam-line).");
    Ok(ExitCode::SUCCESS)
}

/// `gate steam list|on|off [appid...]`: put the gate in front of Steam games (Steam closed).
fn gate_steam(args: &[String]) -> Result<ExitCode, String> {
    use kwezt_core::steam_gate as sg;
    let action = args.first().map(String::as_str).unwrap_or("list");
    let only: Vec<&String> = args.iter().skip(1).collect();
    let roots = sg::steam_roots();
    if roots.is_empty() {
        return Err(match sg::flatpak_steam() {
            Some(_) => "Only the Flatpak version of Steam is installed. It cannot start programs outside its sandbox, so the gate cannot work with it. Install Steam from the Software Manager's system package (not Flatpak) to use the gate.".into(),
            None => "Steam was not found on this computer.".into(),
        });
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    for root in &roots {
        let mut games = sg::installed_games(root);
        if !only.is_empty() {
            games.retain(|g| only.iter().any(|o| *o == &g.appid || g.name.eq_ignore_ascii_case(o)));
        }
        let configs = sg::localconfigs(root);
        match action {
            "list" => {
                let opts: Vec<(String, String)> = configs.iter().filter_map(|c| sg::launch_options(c).ok()).flatten().collect();
                println!("Steam games in {}:", root.display());
                for g in &games {
                    let gated = opts.iter().any(|(id, o)| id == &g.appid && sg::is_gated(o));
                    println!("  {} {:<8} {}", if gated { "[gated]" } else { "[free] " }, g.appid, g.name);
                }
                println!("Gate them all with: kwezt-games gate steam on   (Steam must be closed)");
            }
            "on" | "off" => {
                if sg::steam_running() {
                    return Err("Close Steam first (Steam menu > Exit): Steam rewrites its settings when it exits and would undo the change.".into());
                }
                if games.is_empty() {
                    println!("No matching Steam games found.");
                    continue;
                }
                let mut changed = 0;
                for c in &configs {
                    changed += sg::apply(c, &games, &exe, action == "on")?;
                }
                if action == "on" {
                    println!("Gate added to {changed} launch option(s) for {} game(s). Games now ask Kwezt before they start; online games are only gated, never touched.", games.len());
                    println!("Undo any time with: kwezt-games gate steam off   (a backup is next to localconfig.vdf)");
                } else {
                    println!("Gate removed from {changed} launch option(s). Your other launch options are kept.");
                }
            }
            _ => return Err("use: kwezt-games gate steam list | on | off [appid or game name...]".into()),
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn run_gate(args: &[String]) -> Result<ExitCode, String> {
    if matches!(args.first().map(String::as_str), None | Some("check") | Some("mode")) {
        return gate_info(args);
    }
    if args.first().map(String::as_str) == Some("steam") {
        return gate_steam(&args[1..]);
    }
    let split = args.iter().position(|a| a == "--").ok_or("use: kwezt-games gate [--name NAME] -- <game command>")?;
    let (opts, cmd) = (&args[..split], &args[split + 1..]);
    if cmd.is_empty() {
        return Err("no game command after --".into());
    }
    let name_opt = opts.iter().position(|a| a == "--name").and_then(|i| opts.get(i + 1)).map(String::as_str);
    let name = game_name(name_opt, cmd);

    let dir = data_dir();
    let ctx = Ctx { cfg: load_config(&dir)?, settings: load_settings(&dir)?, ledger: Ledger::new(dir.join("events.jsonl")), dir };
    let rules = ctx.settings.gate.clone();
    let b = balance(&ctx.ledger.events().map_err(|e| e.to_string())?);

    let mut playtime = match gate::decide(&b, &rules) {
        Decision::Allow { playtime_secs } => playtime_secs,
        Decision::Block(why) => {
            let why = why.to_string();
            show_locked(gate_ui(), &why);
            println!("{why}");
            return Ok(ExitCode::from(1));
        }
    };
    if let Some(left) = playtime {
        notify("Kwezt", &format!("{name}: {} of playtime left.", fmt_secs(left)));
    }

    let mut child = Command::new(&cmd[0]).args(&cmd[1..]).spawn().map_err(|e| format!("could not start {}: {e}", cmd[0]))?;
    let started = Instant::now();
    let mut last_flush = Instant::now();
    let mut warned = false;
    let mut last_timeup: Option<Instant> = None;
    let flush = |secs: u64, ctx: &Ctx| {
        if secs > 0 {
            let _ = ctx.ledger.append(&Event::new(&ctx.cfg.device_id, EventKind::PlaytimeUsed { seconds: secs as i64, game: name.clone() }));
        }
    };
    let status = loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            break st;
        }
        sleep(Duration::from_secs(1));
        if let Some(left0) = playtime {
            let left = left0 - started.elapsed().as_secs() as i64;
            match gate::tick(left, warned, &rules) {
                Tick::Fine => {}
                Tick::Warn => {
                    warned = true;
                    notify("Kwezt", &format!("{} of playtime left in {name}. Time to find a save point.", fmt_secs(left)));
                }
                Tick::TimeUp => {
                    if last_timeup.map(|t| t.elapsed() >= Duration::from_secs(300)).unwrap_or(true) {
                        last_timeup = Some(Instant::now());
                        notify("Kwezt: playtime is up", &format!("Please save and stop {name}. Extra time is paid from your next voucher."));
                    }
                }
            }
            if last_flush.elapsed() >= Duration::from_secs(300) {
                flush(last_flush.elapsed().as_secs(), &ctx);
                last_flush = Instant::now();
            }
        }
    };
    if playtime.take().is_some() {
        flush(last_flush.elapsed().as_secs(), &ctx);
    }
    Ok(ExitCode::from(status.code().unwrap_or(1).clamp(0, 255) as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(at: i64, kind: EventKind) -> Event {
        Event { id: at.to_string(), device: "d".into(), at_ms: at, kind }
    }

    #[test]
    fn reacts_to_recent_events_only() {
        let now = 100_000_000;
        let a = ev(now - 1000, EventKind::TaskDone { title: "Dishes".into(), grade: "easy".into(), favor: 10, source: None, buffs: vec![] });
        let old = ev(now - 3_600_000, EventKind::TaskDone { title: "Old".into(), grade: "easy".into(), favor: 10, source: None, buffs: vec![] });
        let m1 = ev(now, EventKind::TaskMissed { title: "Gym".into(), grade: "hard".into(), debt: 18, source: None });
        let m2 = ev(now, EventKind::TaskMissed { title: "Taxes".into(), grade: "epic".into(), debt: 30, source: None });
        let free = ev(now, EventKind::TaskMissed { title: "Read".into(), grade: "easy".into(), debt: 0, source: None });
        let r = react(&[&a, &old], now);
        assert_eq!(r, Round { banners: vec!["Quest complete! Dishes  +10 Favor".into()], punished: 0 });
        let r = react(&[&m1, &m2, &free], now);
        assert_eq!(r.punished, 2);
        assert_eq!(r.banners, vec!["Missed: Read (no Debt, untagged)".to_string(), "Bane! 2 quests missed  +48 Debt".to_string()]);
    }
}
