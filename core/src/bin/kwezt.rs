//! `kwezt`: command-line front end to the Kwezt core (Linux first; also builds on Windows).
//!
//! Run `kwezt help` for the commands. Data lives in ~/.local/share/kwezt on Linux and
//! %APPDATA%\kwezt on Windows, or wherever KWEZT_DATA_DIR points.

use kwezt_core::capture;
use kwezt_core::grading::{grade, Grade, Outcome, Tables};
use kwezt_core::lan;
use kwezt_core::ledger::{balance, Event, EventKind, Ledger};
use kwezt_core::profile::{self, Profile};
use kwezt_core::sp;
use kwezt_core::sync;
use lan::Peers;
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
  sync [<folder>]          Sync now: with your devices on this network, and through a shared
                           folder if you gave one (remembered after the first time)
  lan                      Keep syncing with your devices on this network (leave it running)
  lan install              Keep syncing in the background, also after every login
  lan uninstall            Stop syncing in the background
  lan every <minutes>      How often to sync on its own (0 = only when you ask; default 15)
  pair                     Show a code to add another device to your profile
  join <code> [<address>]  Join the profile of the device showing that code
  peers                    Show the devices this one has synced with
  peer add <ip:port>       Sync with a device at this address too (when it can't be found)
  peer forget <ip:port|name>  Stop using a device or address
  profile [name \"<name>\"]  Show your profile, or rename it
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
    /// Settings written by the app or other commands (auto_sync_minutes, ...): kept as they are.
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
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
    let cfg = Config { device_id: uuid::Uuid::new_v4().to_string(), sync_folder: None, sp: None, extra: Default::default() };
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

fn lan_node(dir: &Path, cfg: &Config) -> Result<lan::Node, String> {
    let profile = Profile::load_or_create(dir, &profile::default_name()).map_err(|e| e.to_string())?;
    Ok(lan::Node {
        data_dir: dir.to_path_buf(),
        device_id: cfg.device_id.clone(),
        device_name: lan::device_name(),
        profile,
        app_version: env!("KWEZT_APP_VERSION").to_string(),
    })
}

const LAN_AUTOSTART: &str = "kwezt-sync.desktop";

/// Runs `kwezt lan --background` now and after every login (hidden, no window).
fn lan_install(dir: &Path) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    #[cfg(target_os = "windows")]
    {
        let startup = dirs::config_dir().ok_or_else(|| std::io::Error::other("no AppData folder"))?.join("Microsoft\\Windows\\Start Menu\\Programs\\Startup");
        std::fs::create_dir_all(&startup)?;
        let vbs = startup.join("kwezt-sync.vbs");
        std::fs::write(&vbs, format!("CreateObject(\"WScript.Shell\").Run \"\"\"{}\"\" lan --background\", 0, False\r\n", exe.display()))?;
        std::process::Command::new("wscript").arg(&vbs).spawn()?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let autostart = dirs::config_dir().ok_or_else(|| std::io::Error::other("no config folder"))?.join("autostart");
        std::fs::create_dir_all(&autostart)?;
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=Kwezt sync\nComment=Keeps Kwezt in step with your other devices on this network\nExec=\"{}\" lan --background\nNoDisplay=true\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
            exe.display()
        );
        std::fs::write(autostart.join(LAN_AUTOSTART), entry)?;
        if !lan::port_taken_locally(lan_port()) {
            std::process::Command::new(&exe)
                .args(["lan", "--background"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()?;
        }
    }
    let m = lan::auto_sync_minutes(dir);
    println!("Kwezt now syncs in the background with your devices on this network, also after every login.");
    if m == 0 {
        println!("Automatic sync is set to off, so it checks every minute only while running. Change: kwezt lan every 15");
    } else {
        println!("Changes go out within seconds; a full check runs every {}. Change: kwezt lan every <minutes>", plural(m as usize, "minute"));
    }
    println!("Turn off: kwezt lan uninstall");
    Ok(())
}

fn lan_uninstall() {
    if let Some(c) = dirs::config_dir() {
        #[cfg(target_os = "windows")]
        let _ = std::fs::remove_file(c.join("Microsoft\\Windows\\Start Menu\\Programs\\Startup\\kwezt-sync.vbs"));
        #[cfg(not(target_os = "windows"))]
        let _ = std::fs::remove_file(c.join("autostart").join(LAN_AUTOSTART));
    }
    // Stop the running background copy.
    #[cfg(unix)]
    let _ = std::process::Command::new("pkill").args(["-f", "kwezt lan --background"]).status();
    #[cfg(windows)]
    let _ = std::process::Command::new("wmic").args(["process", "where", "CommandLine like '%lan --background%' and Name='kwezt.exe'", "call", "terminate"]).status();
    println!("Background sync is off. Sync by hand with kwezt sync, or run kwezt lan while you need it.");
}

fn lan_port() -> u16 {
    std::env::var("KWEZT_LAN_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(lan::DEFAULT_PORT)
}

/// How long `kwezt sync` and `kwezt join` look for devices (KWEZT_LAN_SCAN_MS overrides).
fn scan_time(default_ms: u64) -> std::time::Duration {
    std::time::Duration::from_millis(std::env::var("KWEZT_LAN_SCAN_MS").ok().and_then(|p| p.parse().ok()).unwrap_or(default_ms))
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{n} {word}s")
    }
}

fn ago(ms: i64) -> String {
    let s = (kwezt_core::ledger::now_ms() - ms).max(0) / 1000;
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86_399 => format!("{} h ago", s / 3600),
        _ => format!("{} days ago", s / 86_400),
    }
}

/// This computer's addresses on the local network, for typing into another device by hand.
fn local_addresses() -> Vec<String> {
    // Asking the OS which address it would use for an outside destination; nothing is sent.
    let mut out = Vec::new();
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("192.0.2.1:9").is_ok() {
            if let Ok(a) = sock.local_addr() {
                out.push(a.ip().to_string());
            }
        }
    }
    out
}

fn run_lan_cmd(cmd: &str, rest: &[String], dir: &Path, cfg: &Config, ledger: &Ledger) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    let node = lan_node(dir, cfg)?;
    match cmd {
        "lan" => match rest.first().map(String::as_str).unwrap_or("") {
            "" | "--background" => {
                let quiet = rest.first().map(String::as_str) == Some("--background");
                let minutes = lan::auto_sync_minutes(dir);
                // `kwezt lan` asked for by hand still syncs when automatic sync is off.
                let every = std::time::Duration::from_secs(u64::from(if minutes == 0 { 1 } else { minutes }) * 60);
                if !quiet {
                    println!("Kwezt is syncing with {}'s devices on this network. Leave this window open; press Ctrl+C to stop.", node.profile.name);
                    println!("Changes go out within seconds; a full check runs every {}.", plural(every.as_secs() as usize / 60, "minute"));
                }
                if lan::port_taken_locally(lan_port()) {
                    if quiet {
                        return Ok(());
                    }
                    println!("(Another Kwezt on this computer already uses port {}; this one uses a free port.)", lan_port());
                }
                let svc = lan::Service::start_every(node.clone(), lan_port(), every, move |n| {
                    if quiet {
                        return;
                    }
                    match n {
                        lan::Note::Listening { port } => println!("Listening on port {port}."),
                        lan::Note::Found { .. } => {}
                        lan::Note::Synced { peer, received, sent, .. } => {
                            println!("Synced with {}: {} in, {} out.", peer.device_name, plural(received, "event"), plural(sent, "event"))
                        }
                        lan::Note::Failed { what, error } => eprintln!("({what}: {error})"),
                    }
                })
                .map_err(io)?;
                let _ = svc.port;
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(3600));
                }
            }
            "every" => {
                let m: u32 = rest.get(1).and_then(|m| m.parse().ok()).ok_or("use kwezt lan every <minutes>, e.g. kwezt lan every 30 (0 = only when you ask)")?;
                lan::set_auto_sync_minutes(dir, m).map_err(io)?;
                if m == 0 {
                    println!("Automatic sync is off. Sync by hand with kwezt sync (or Sync now in the app).");
                } else {
                    println!("Kwezt syncs on its own every {} (changes still go out within seconds while it runs).", plural(m as usize, "minute"));
                    println!("A running kwezt lan or app picks this up when it starts again.");
                }
            }
            "install" => lan_install(dir).map_err(io)?,
            "uninstall" => lan_uninstall(),
            other => return Err(format!("unknown 'kwezt lan {other}'. Use kwezt lan, kwezt lan install, kwezt lan uninstall or kwezt lan every <minutes>")),
        },
        "pair" => {
            let window = lan::pair::PairingWindow::open(lan::pair::Code::random()).map_err(io)?;
            let code = window.code.clone();
            let daemon = lan::discovery::start().ok();
            if let Some(d) = &daemon {
                let instance = format!("kwezt-pair-{}", code.slot);
                lan::discovery::announce(d, &instance, &cfg.device_id, window.port(), &[("pc", &code.slot)]).map_err(io)?;
            }
            println!("On the new device, run:  kwezt join {}", code.display());
            for ip in local_addresses() {
                println!("(If it can't find this computer, run:  kwezt join {} {ip}:{})", code.display(), window.port());
            }
            println!("Waiting up to 5 minutes. The code works once.");
            let res = window.wait(std::time::Duration::from_secs(300), &node.profile, ledger, &node.hello());
            if let Some(d) = daemon {
                let _ = d.shutdown();
            }
            let o = res.map_err(io)?;
            println!("{} joined {}'s profile. Synced: {} in, {} out.", o.peer.device_name, node.profile.name, plural(o.received, "event"), plural(o.sent, "event"));
            println!("Keep them in step with kwezt lan (leave it running) or kwezt sync.");
        }
        "join" => {
            let code = rest
                .first()
                .and_then(|c| lan::pair::Code::parse(c))
                .ok_or("type the code shown by kwezt pair on your other device, e.g. kwezt join 42-381-907")?;
            let addr: std::net::SocketAddr = match rest.get(1) {
                Some(a) => a.parse().map_err(|_| format!("'{a}' is not an address like 192.168.1.20:40123"))?,
                None => {
                    println!("Looking for the other device...");
                    let daemon = lan::discovery::start().map_err(io)?;
                    let found = lan::pair::find_window(&daemon, &code, scan_time(15_000)).map_err(io)?;
                    let _ = daemon.shutdown();
                    found.ok_or(
                        "no device with that code found on this network. Check that both are on the same Wi-Fi \
                         and kwezt pair is still waiting, or add the address it shows: kwezt join <code> <address>",
                    )?
                }
            };
            let (p, o) = lan::pair::join(addr, &code, ledger, &node.hello()).map_err(io)?;
            p.save(dir).map_err(io)?;
            println!("Joined {}'s profile from {}. Synced: {} in, {} out.", p.name, o.peer.device_name, plural(o.received, "event"), plural(o.sent, "event"));
            if o.sent > 0 {
                println!("This device's earlier events were kept and are now part of {}'s profile.", p.name);
            }
            Peers::note(dir, &o.peer, Some(addr));
        }
        "peers" => {
            let peers = Peers::load(dir);
            if peers.devices.is_empty() && peers.manual.is_empty() {
                println!("No other devices yet. Add one with kwezt pair (here) and kwezt join (there).");
            }
            for info in peers.devices.values() {
                let app = if info.app.is_empty() { String::new() } else { format!(", Kwezt {}", info.app) };
                println!("{}  at {}  last synced {}{app}", info.name, info.addr, ago(info.last_sync_ms));
            }
            for m in &peers.manual {
                println!("{m}  (added by hand)");
            }
        }
        "peer" => {
            let mut peers = Peers::load(dir);
            match (rest.first().map(String::as_str), rest.get(1)) {
                (Some("add"), Some(a)) => {
                    let addr: std::net::SocketAddr = a
                        .parse()
                        .or_else(|_| format!("{a}:{}", lan::DEFAULT_PORT).parse())
                        .map_err(|_| format!("'{a}' is not an address like 192.168.1.20:47821"))?;
                    if !peers.manual.contains(&addr.to_string()) {
                        peers.manual.push(addr.to_string());
                    }
                    peers.save(dir).map_err(io)?;
                    println!("Added {addr}. kwezt sync and kwezt lan will sync with it too.");
                }
                (Some("forget"), Some(what)) => {
                    let before = peers.devices.len() + peers.manual.len();
                    peers.manual.retain(|m| m != what);
                    peers.devices.retain(|id, i| id != what && &i.name != what && &i.addr != what);
                    if peers.devices.len() + peers.manual.len() == before {
                        return Err(format!("no device or address '{what}'. See kwezt peers"));
                    }
                    peers.save(dir).map_err(io)?;
                    println!("Forgotten. (A device of your profile that is still on the network will be found again.)");
                }
                _ => return Err("use kwezt peer add <ip:port> or kwezt peer forget <ip:port|name>".into()),
            }
        }
        "profile" => {
            let mut p = node.profile.clone();
            if rest.first().map(String::as_str) == Some("name") {
                let name = rest[1..].join(" ");
                if name.trim().is_empty() {
                    return Err("type the new name, e.g. kwezt profile name \"Claudius\"".into());
                }
                p.name = name.trim().to_string();
                p.save(dir).map_err(io)?;
                println!("Profile renamed to {}. Other devices show the new name after they pair again.", p.name);
            } else {
                println!("Profile:   {}", p.name);
                println!("Id:        {}", p.id);
                println!("This device: {} ({})", node.device_name, cfg.device_id);
                println!("Devices:   {}", Peers::load(dir).devices.len() + 1);
            }
        }
        _ => unreachable!(),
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
                        .append(&Event::new(&cfg.device_id, EventKind::TaskDone { title: c.title.clone(), grade: g.grade.clone(), favor: g.favor, source: None, buffs: vec![] }))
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
                    EventKind::ChestRolled { tier, .. } => format!("chest     {tier} chest dropped"),
                    EventKind::ChestOpened { .. } => "chest     opened".to_string(),
                    EventKind::ItemBought { name, cost, currency, .. } => format!("bought    {name}  {cost} {currency}"),
                    EventKind::ItemRedeemed { .. } => "enjoyed   a reward".to_string(),
                    EventKind::RansomPaid { amount, .. } => format!("ransom    {amount} Favor to the Collector"),
                    EventKind::CardPlayed { kind, .. } => format!("card      {kind} played"),
                    EventKind::HabitLogged { kind, amount, .. } => format!("{kind:<9} {amount} logged"),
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
            let mut anything = false;
            if let Some(folder) = cfg.sync_folder.clone() {
                anything = true;
                match sync::sync(&ledger, &cfg.device_id, &folder) {
                    Ok(r) => {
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
                    Err(e) => eprintln!("Folder sync failed: {e}"),
                }
            }
            let node = lan_node(&dir, &cfg)?;
            for r in lan::sync_once(&node, scan_time(3000)).map_err(io)? {
                anything = true;
                match r.result {
                    Ok(o) => println!("Synced with {}: {} in, {} out.", o.peer.device_name, plural(o.received, "event"), plural(o.sent, "event")),
                    Err(e) => println!("Could not reach {} at {}: {e}", r.name, r.addr),
                }
            }
            if !anything {
                println!("No other device found. On another device of yours, run kwezt lan (or pair it first: kwezt pair here, kwezt join there).");
                println!("To sync through a shared folder instead: kwezt sync ~/Nextcloud/Kwezt");
            }
        }
        "lan" | "pair" | "join" | "peers" | "peer" | "profile" => run_lan_cmd(cmd, rest, &dir, &cfg, &ledger)?,
        "sp" => run_sp(rest, &dir, &mut cfg, &ledger, &tables)?,
        "where" => {
            println!("Data folder: {}", dir.display());
            println!("Device id:   {}", cfg.device_id);
            match &cfg.sync_folder {
                Some(f) => println!("Sync folder: {}", f.display()),
                None => println!("Sync folder: not set (kwezt sync <folder>)"),
            }
            if let Ok(Some(p)) = Profile::load(&dir) {
                println!("Profile:     {} ({})", p.name, p.id);
            }
            println!("LAN port:    {}", lan_port());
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
