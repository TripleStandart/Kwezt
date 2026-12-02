//! `kwezt`: command-line front end to the Kwezt core (Linux first; also builds on Windows).
//!
//! Run `kwezt help` for the commands. Data lives in ~/.local/share/kwezt on Linux and
//! %APPDATA%\kwezt on Windows, or wherever KWEZT_DATA_DIR points.

use kwezt_core::capture;
use kwezt_core::grading::{grade, Grade, Outcome, Tables};
use kwezt_core::ledger::{balance, Event, EventKind, Ledger};
use kwezt_core::sp;
use kwezt_core::sync;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[path = "../cli_tasks.rs"]
mod tasks;

const HELP: &str = "\
Kwezt: every task a quest, every quest pays.

Usage: kwezt <command> [arguments]

Quick-capture syntax for tasks:  Fix bike #hard ~30m !1 @tomorrow +Home
  #grade   trivial, easy, medium, hard or epic (no grade = easy, reward only)
  ~time    estimate, e.g. ~30m, ~2h, ~1h30m
  !1..!4   priority, 1 = most urgent
  @when    due day (see below)
  +Name    project

Commands:
  done \"<task>\"            Finish a task and earn Favor (one of yours, or an ad-hoc one)
  miss \"<task>\"            Record a missed task (adds Debt if it has a grade)
  grade \"<task>\"           Show what a task is worth, without recording anything
  capture \"<task>\"         Put a task in the inbox for later
  spend <amount> \"<what>\"  Spend Favor in the shop
  pay <amount> \"<why>\"     Pay off Debt
  balance                  Show Favor, Debt and XP
  log [N]                  Show the last N events (default 20)
  sync [<folder>]          Sync through a shared folder (remembered after the first time)
  sp connect <token>       Link Super Productivity (desktop app, local REST API)
  sp pull                  Earn Favor for tasks finished in Super Productivity, Debt for overdue ones
  sp list                  Show open Super Productivity tasks and what each is worth
  sp disconnect            Forget the Super Productivity link
  where                    Show where Kwezt keeps its data
  help                     Show this text
";

#[derive(Serialize, Deserialize)]
struct Config {
    device_id: String,
    #[serde(default)]
    sync_folder: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sp: Option<SpLink>,
}

/// Super Productivity link. Kept in this device's config only, never in the sync folder.
#[derive(Serialize, Deserialize)]
struct SpLink {
    token: String,
    #[serde(default = "default_sp_addr")]
    addr: String,
    /// Connect time: tasks finished before it are history, not rewards.
    since_ms: i64,
}

fn default_sp_addr() -> String {
    sp::DEFAULT_ADDR.to_string()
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
    // First run on this device: give it a permanent id.
    let cfg = Config { device_id: uuid::Uuid::new_v4().to_string(), sync_folder: None, sp: None };
    save_config(dir, &cfg)?;
    Ok(cfg)
}

fn save_config(dir: &Path, cfg: &Config) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let path = dir.join("config.json");
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    // The file can hold the Super Productivity token: readable by this user only.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// The Kwezt day (`YYYY-MM-DD`) of a moment: days start at 04:00 local time, so a task
/// finished at 1 AM still counts for the evening before.
fn kwezt_day(ms: i64) -> String {
    use chrono::{Local, TimeZone};
    let t = Local.timestamp_millis_opt(ms).single().unwrap_or_else(Local::now) - chrono::Duration::hours(4);
    t.format("%Y-%m-%d").to_string()
}

/// The address to reach SP at. KWEZT_SP_ADDR overrides it (used by tests).
fn sp_addr(link: &SpLink) -> String {
    std::env::var("KWEZT_SP_ADDR").unwrap_or_else(|_| link.addr.clone())
}

fn run_sp(rest: &[String], dir: &Path, cfg: &mut Config, ledger: &Ledger, tables: &Tables) -> Result<(), String> {
    let sub = rest.first().map(String::as_str).unwrap_or("");
    let not_linked = "Super Productivity is not linked yet. Run: kwezt sp connect <token>";
    match sub {
        "connect" => {
            let token = rest.get(1).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).ok_or(
                "give the token: in Super Productivity open Settings > Misc, switch on \
                 Enable local REST API, copy the Access Token, then run kwezt sp connect <token>",
            )?;
            let link = SpLink { token, addr: default_sp_addr(), since_ms: kwezt_core::ledger::now_ms() };
            let snap = sp::fetch(&sp_addr(&link), &link.token).map_err(|e| e.to_string())?;
            let open = snap.tasks.iter().filter(|t| !t.is_done && t.is_leaf()).count();
            cfg.sp = Some(link);
            save_config(dir, cfg)?;
            println!("Connected to Super Productivity: {open} open task(s).");
            println!("Tasks you finish from now on earn Favor; overdue ones from tomorrow on add Debt.");
            println!("Run kwezt sp pull whenever you want to collect.");
        }
        "pull" => {
            let link = cfg.sp.as_ref().ok_or(not_linked)?;
            let snap = sp::fetch(&sp_addr(link), &link.token).map_err(|e| e.to_string())?;
            let now = kwezt_core::ledger::now_ms();
            let win = sp::Window { since_ms: link.since_ms, since_day: kwezt_day(link.since_ms), today: kwezt_day(now), now_ms: now };
            let existing = ledger.events().map_err(|e| e.to_string())?;
            let new = sp::plan(&snap, &existing, &cfg.device_id, &win, tables);
            for e in &new {
                ledger.append(e).map_err(|e| e.to_string())?;
                match &e.kind {
                    EventKind::TaskDone { title, favor, .. } => println!("Quest complete: {title}  +{favor} Favor"),
                    EventKind::TaskMissed { title, debt, .. } if *debt > 0 => println!("Missed: {title}  +{debt} Debt"),
                    EventKind::TaskMissed { title, .. } => println!("Missed: {title}  no Debt (untagged)"),
                    EventKind::DebtCleared { amount, .. } => println!("  finished late: half Favor, {amount} Debt cleared"),
                    _ => {}
                }
            }
            if new.is_empty() {
                println!("Nothing new from Super Productivity.");
            }
            let b = balance(&ledger.events().map_err(|e| e.to_string())?);
            println!("Favor {}   Debt {}   XP {}", b.favor, b.debt, b.xp);
        }
        "list" => {
            let link = cfg.sp.as_ref().ok_or(not_linked)?;
            let snap = sp::fetch(&sp_addr(link), &link.token).map_err(|e| e.to_string())?;
            let mut shown = 0;
            for t in snap.tasks.iter().filter(|t| !t.is_done && t.is_leaf()) {
                let item = t.to_item(&snap.tags);
                let (Ok(done), Ok(missed)) = (grade(&item, Outcome::Done, tables), grade(&item, Outcome::Missed, tables)) else {
                    continue;
                };
                let due = t.due().map(|d| format!("  due {d}")).unwrap_or_default();
                let risk = if missed.punishable { format!(", miss -{} Debt", missed.debt) } else { String::new() };
                println!("{}  [{}] +{} Favor{risk}{due}", t.title, done.grade, done.favor);
                shown += 1;
            }
            if shown == 0 {
                println!("No open tasks in Super Productivity.");
            }
        }
        "disconnect" => {
            cfg.sp = None;
            save_config(dir, cfg)?;
            println!("Super Productivity link removed. Events already earned stay in your ledger.");
        }
        _ => return Err("use kwezt sp connect <token>, kwezt sp pull, kwezt sp list or kwezt sp disconnect".into()),
    }
    Ok(())
}

fn describe(g: &Grade) -> String {
    let source = match g.grade_source {
        kwezt_core::grading::GradeSource::Override => "override",
        kwezt_core::grading::GradeSource::Tag => "tag",
        kwezt_core::grading::GradeSource::Bracket => "bracket word",
        kwezt_core::grading::GradeSource::Untagged => "untagged",
    };
    format!("{} ({source}), W = {} x {} x {} = {}", g.grade, g.d, g.t, g.s, g.w)
}

fn joined(args: &[String]) -> Result<String, String> {
    let line = args.join(" ");
    if line.trim().is_empty() {
        Err("type the task after the command, e.g. kwezt done \"Fix bike #hard ~30m\"".into())
    } else {
        Ok(line)
    }
}

fn amount_and_reason(args: &[String]) -> Result<(i64, String), String> {
    let amount: i64 = args
        .first()
        .and_then(|a| a.parse().ok())
        .filter(|a| *a > 0)
        .ok_or("give a positive whole number first, e.g. kwezt spend 50 \"Chocolate\"")?;
    Ok((amount, args[1..].join(" ")))
}

fn run(args: Vec<String>) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let rest = &args[args.len().min(1)..];
    if matches!(cmd, "help" | "-h" | "--help") {
        print!("{HELP}\n{}", tasks::HELP);
        return Ok(());
    }

    let dir = data_dir();
    let mut cfg = load_config(&dir)?;
    let ledger = Ledger::new(dir.join("events.jsonl"));
    let tables = Tables::default();
    let io = |e: std::io::Error| e.to_string();

    match cmd {
        "done" if tasks::done(&joined(rest)?, &ledger, &cfg.device_id, &tables)? => {}
        "add" => tasks::add(rest, &ledger, &cfg.device_id, &tables)?,
        "edit" => tasks::edit(rest, &ledger, &cfg.device_id, &tables)?,
        "delete" | "rm" => tasks::delete(rest, &ledger, &cfg.device_id, &tables)?,
        "list" | "ls" => tasks::list(&ledger, &cfg.device_id, &tables)?,
        "today" => tasks::today(&ledger, &cfg.device_id, &tables)?,
        "week" => tasks::week(rest, &ledger, &cfg.device_id, &tables)?,
        "month" => tasks::month(rest, &ledger, &cfg.device_id, &tables)?,
        "remind" => tasks::remind(rest, &ledger, &dir, &cfg.device_id, &tables)?,
        "timer" => tasks::timer(rest, &ledger, &dir, &cfg.device_id, &tables)?,
        "pomodoro" | "pomo" => tasks::pomodoro(rest, &ledger, &cfg.device_id, &tables)?,
        "done" | "miss" | "grade" => {
            let line = joined(rest)?;
            let c = capture::parse(&line);
            let outcome = if cmd == "miss" { Outcome::Missed } else { Outcome::Done };
            let g = grade(&c.to_item(), outcome, &tables).map_err(|e| e.to_string())?;
            match cmd {
                "grade" => {
                    let done = grade(&c.to_item(), Outcome::Done, &tables).map_err(|e| e.to_string())?;
                    let missed = grade(&c.to_item(), Outcome::Missed, &tables).map_err(|e| e.to_string())?;
                    println!("{}: {}", c.title, describe(&done));
                    println!("Finish: +{} Favor. Miss: {} Debt.", done.favor, missed.debt);
                }
                "done" => {
                    ledger
                        .append(&Event::new(&cfg.device_id, EventKind::TaskDone { title: c.title.clone(), grade: g.grade.clone(), favor: g.favor, source: None }))
                        .map_err(io)?;
                    println!("Quest complete: {}  +{} Favor  [{}]", c.title, g.favor, describe(&g));
                }
                _ => {
                    ledger
                        .append(&Event::new(&cfg.device_id, EventKind::TaskMissed { title: c.title.clone(), grade: g.grade.clone(), debt: g.debt, source: None }))
                        .map_err(io)?;
                    if g.punishable {
                        println!("Missed: {}  +{} Debt  [{}]", c.title, g.debt, describe(&g));
                    } else {
                        println!("Missed: {}  no Debt (untagged tasks are never punished)", c.title);
                    }
                }
            }
        }
        "capture" => {
            let line = joined(rest)?;
            let c = capture::parse(&line);
            ledger.append(&Event::new(&cfg.device_id, EventKind::Captured { title: c.title.clone(), line })).map_err(io)?;
            println!("Added to inbox: {}", c.title);
        }
        "spend" => {
            let (amount, reason) = amount_and_reason(rest)?;
            let b = balance(&ledger.events().map_err(io)?);
            if amount > b.favor {
                return Err(format!("not enough Favor: you have {}, this costs {amount}", b.favor));
            }
            ledger.append(&Event::new(&cfg.device_id, EventKind::FavorSpent { amount, reason: reason.clone() })).map_err(io)?;
            println!("Spent {amount} Favor on {reason}. Favor left: {}", b.favor - amount);
        }
        "pay" => {
            let (amount, reason) = amount_and_reason(rest)?;
            ledger.append(&Event::new(&cfg.device_id, EventKind::DebtCleared { amount, reason })).map_err(io)?;
            println!("Paid {amount} Debt. Debt now: {}", balance(&ledger.events().map_err(io)?).debt);
        }
        "balance" => {
            tasks::load(&ledger, &cfg.device_id, &tables, true)?;
            let b = balance(&ledger.events().map_err(io)?);
            println!("Favor {}   Debt {}   XP {}   ({} done, {} missed)", b.favor, b.debt, b.xp, b.done, b.missed);
        }
        "log" => {
            let n: usize = rest.first().and_then(|a| a.parse().ok()).unwrap_or(20);
            let events = ledger.events().map_err(io)?;
            for e in events.iter().rev().take(n).rev() {
                let what = match &e.kind {
                    EventKind::Captured { title, .. } => format!("captured  {title}"),
                    EventKind::TaskDone { title, favor, .. } => format!("done      {title}  +{favor} Favor"),
                    EventKind::TaskMissed { title, debt, .. } => format!("missed    {title}  +{debt} Debt"),
                    EventKind::FavorSpent { amount, reason } => format!("spent     {amount} Favor  {reason}"),
                    EventKind::DebtCleared { amount, reason } => format!("paid      {amount} Debt  {reason}"),
                    EventKind::DebtAdded { amount, reason } => format!("debt      +{amount} Debt  {reason}"),
                    EventKind::PlaytimeBought { minutes, cost } => format!("playtime  {minutes} min bought for {cost} Favor"),
                    EventKind::PlaytimeUsed { seconds, game } => format!("played    {game}  {} min", (seconds + 30) / 60),
                    EventKind::ItemSet { fields, .. } => match fields.get("title").and_then(|t| t.as_str()) {
                        Some(t) if fields.len() > 2 || !fields.contains_key("deleted") => format!("task      {t}"),
                        _ => "task      edited".to_string(),
                    },
                    EventKind::TimeLogged { minutes, kind, .. } => format!("{:<9} {minutes} min", kind),
                };
                let mine = if e.device == cfg.device_id { "" } else { "  (other device)" };
                println!("{}  {what}{mine}", format_time(e.at_ms));
            }
            if events.is_empty() {
                println!("Nothing yet. Try: kwezt done \"Water plants\"");
            }
        }
        "sync" => {
            if let Some(f) = rest.first() {
                cfg.sync_folder = Some(PathBuf::from(f));
                save_config(&dir, &cfg)?;
            }
            let folder = cfg
                .sync_folder
                .clone()
                .ok_or("give the shared folder once, e.g. kwezt sync ~/Nextcloud/Kwezt")?;
            let r = sync::sync(&ledger, &cfg.device_id, &folder).map_err(io)?;
            println!(
                "Synced with {}: {} new events received, {} of yours shared, {} other device(s).",
                folder.display(),
                r.received,
                r.published,
                r.peers
            );
            if r.skipped_lines > 0 {
                println!("{} unreadable line(s) skipped; they are usually files still syncing. Run sync again later.", r.skipped_lines);
            }
        }
        "sp" => run_sp(rest, &dir, &mut cfg, &ledger, &tables)?,
        "where" => {
            println!("Data folder: {}", dir.display());
            println!("Device id:   {}", cfg.device_id);
            match &cfg.sync_folder {
                Some(f) => println!("Sync folder: {}", f.display()),
                None => println!("Sync folder: not set (kwezt sync <folder>)"),
            }
            match &cfg.sp {
                Some(l) => println!("Super Productivity: linked at {}", l.addr),
                None => println!("Super Productivity: not linked (kwezt sp connect <token>)"),
            }
        }
        other => return Err(format!("unknown command '{other}'. Run kwezt help")),
    }
    Ok(())
}

/// UTC date and time, without pulling in a date library.
fn format_time(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} UTC", tod / 3600, (tod % 3600) / 60)
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("kwezt: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn time_format() {
        assert_eq!(super::format_time(0), "1970-01-01 00:00 UTC");
        assert_eq!(super::format_time(1_796_193_206_000), "2026-12-02 06:33 UTC");
    }
}
