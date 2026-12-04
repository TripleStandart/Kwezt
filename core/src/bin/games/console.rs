//! `kwezt-games console`: boons for PC games with a console (see `kwezt_core::consolepack`).
//! Kwezt opens the game's console, types the boon's commands and closes it again, only while
//! that game is the window in front. Linux: xdotool on an X11 session. Windows: SendInput.

use super::Ctx;
use kwezt_core::blocklist;
use kwezt_core::consolepack::{self, Console, Pack};
use kwezt_core::ledger::{balance, Event, EventKind};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

pub fn dir(ctx: &Ctx) -> std::path::PathBuf {
    ctx.dir.join("consoles")
}

pub fn packs(ctx: &Ctx) -> Vec<Pack> {
    consolepack::load_dir(&dir(ctx)).packs
}

/// Why typing cannot work here, if it cannot (missing tool, Wayland).
pub fn typing_problem() -> Option<String> {
    if cfg!(windows) {
        return None;
    }
    if std::env::var("XDG_SESSION_TYPE").is_ok_and(|s| s.eq_ignore_ascii_case("wayland")) {
        return Some("this is a Wayland session; console boons need the normal (X11) session. Pick it at the log-in screen".into());
    }
    if Command::new("xdotool").arg("version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_err() {
        return Some("the small program xdotool is missing. Install it with: sudo apt install xdotool".into());
    }
    None
}

/// The process id of the window in front.
fn focused_pid() -> Option<u32> {
    if cfg!(windows) {
        let script = r#"Add-Type -Namespace K -Name W -MemberDefinition '[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr h, out uint p);'; $p = 0; [void][K.W]::GetWindowThreadProcessId([K.W]::GetForegroundWindow(), [ref]$p); $p"#;
        let out = Command::new("powershell").args(["-NoProfile", "-Command", script]).output().ok()?;
        return String::from_utf8_lossy(&out.stdout).trim().parse().ok();
    }
    // The window manager's active window; without one (rare), the window with keyboard focus.
    for args in [["getactivewindow", "getwindowpid"], ["getwindowfocus", "getwindowpid"]] {
        if let Ok(out) = Command::new("xdotool").args(args).stderr(Stdio::null()).output() {
            if let Ok(pid) = String::from_utf8_lossy(&out.stdout).trim().parse() {
                return Some(pid);
            }
        }
    }
    None
}

/// The running game for a pack: its process, if one is running.
pub fn running(pack: &Pack, procs: &[blocklist::Proc]) -> Option<u32> {
    procs.iter().find(|p| pack.is_process(&p.exe_name, &p.cmdline)).map(|p| p.pid)
}

/// Whether the game's window is in front (its process, or under Proton the Wine process whose
/// command line names the game).
fn game_in_front(pack: &Pack, procs: &[blocklist::Proc]) -> bool {
    let Some(pid) = focused_pid() else { return false };
    procs.iter().any(|p| p.pid == pid && pack.is_process(&p.exe_name, &p.cmdline))
}

/// The game's folder, from Steam (for the anti-cheat check).
fn game_dir(pack: &Pack) -> Option<std::path::PathBuf> {
    let appid = pack.steam_appid.as_deref()?;
    kwezt_core::steam_gate::steam_roots()
        .iter()
        .flat_map(|r| kwezt_core::steam_gate::installed_games(r))
        .find(|g| g.appid == appid)
        .map(|g| g.dir)
}

/// Checks everything that must hold before typing into a game. Returns the reason not to.
pub fn not_now(pack: &Pack, procs: &[blocklist::Proc]) -> Option<String> {
    if let Some(p) = typing_problem() {
        return Some(p);
    }
    if let Some(ac) = game_dir(pack).as_deref().and_then(consolepack::anti_cheat) {
        return Some(format!("{} has {ac}; Kwezt never touches games with anti-cheat", pack.game));
    }
    running(pack, procs)?;
    if !game_in_front(pack, procs) {
        return Some(format!("{} is not the window in front", pack.game));
    }
    None
}

fn sh(args: &[&str]) -> Result<(), String> {
    let ok = Command::new("xdotool").args(args).status().map_err(|e| e.to_string())?.success();
    if ok { Ok(()) } else { Err(format!("xdotool {} failed", args.first().copied().unwrap_or(""))) }
}

/// Windows scan codes for the keys packs may use.
fn scan(key: &str) -> u16 {
    match key {
        "grave" | "asciitilde" => 0x29,
        "Escape" => 0x01,
        "Return" => 0x1C,
        k if k.starts_with('F') => match k[1..].parse::<u16>().unwrap_or(0) {
            n @ 1..=10 => 0x3A + n,
            11 => 0x57,
            12 => 0x58,
            _ => 0,
        },
        _ => 0,
    }
}

/// Opens the console, types each command with Enter, closes it.
pub fn send(console: &Console, commands: &[String]) -> Result<(), String> {
    let wait = Duration::from_millis(console.delay_ms.max(50));
    if cfg!(windows) {
        let q = |s: &str| format!("'{}'", s.replace('\'', "''"));
        let cmds: Vec<String> = commands.iter().map(|c| q(c)).collect();
        let close = if console.close.is_empty() { 0 } else { scan(&console.close) };
        let script = format!(
            r#"Add-Type -Namespace K -Name I -MemberDefinition '
[StructLayout(LayoutKind.Sequential)] public struct KI {{ public ushort vk; public ushort sc; public uint fl; public uint t; public System.IntPtr x; }}
[StructLayout(LayoutKind.Explicit, Size=40)] public struct IN {{ [FieldOffset(0)] public uint type; [FieldOffset(8)] public KI k; }}
[DllImport("user32.dll")] public static extern uint SendInput(uint n, IN[] i, int s);
public static void Key(ushort sc, uint fl) {{ var a = new IN[1]; a[0].type = 1; a[0].k.sc = sc; a[0].k.fl = fl; SendInput(1, a, System.Runtime.InteropServices.Marshal.SizeOf(typeof(IN))); }}
public static void Scan(ushort sc) {{ Key(sc, 8); Key(sc, 10); }}
public static void Text(string s) {{ foreach (char c in s) {{ Key((ushort)c, 4); Key((ushort)c, 6); System.Threading.Thread.Sleep(15); }} }}';
[K.I]::Scan({open}); Start-Sleep -Milliseconds {ms}
foreach ($c in @({cmds})) {{ [K.I]::Text($c); Start-Sleep -Milliseconds 40; [K.I]::Scan(0x1C); Start-Sleep -Milliseconds {ms} }}
if ({close} -ne 0) {{ [K.I]::Scan({close}) }}"#,
            open = scan(&console.open),
            ms = wait.as_millis(),
            cmds = cmds.join(", "),
            close = close,
        );
        let ok = Command::new("powershell").args(["-NoProfile", "-Command", &script]).status().map_err(|e| e.to_string())?.success();
        return if ok { Ok(()) } else { Err("typing with SendInput failed".into()) };
    }
    sh(&["key", "--clearmodifiers", &console.open])?;
    sleep(wait);
    for c in commands {
        sh(&["type", "--clearmodifiers", "--delay", "25", "--", c])?;
        sleep(Duration::from_millis(40));
        sh(&["key", "--clearmodifiers", "Return"])?;
        sleep(wait);
    }
    if !console.close.is_empty() {
        sh(&["key", "--clearmodifiers", &console.close])?;
    }
    Ok(())
}

pub fn cmd_console(ctx: &Ctx, args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str).unwrap_or("list") {
        "list" => {
            let l = consolepack::load_dir(&dir(ctx));
            for p in &l.problems {
                eprintln!("Skipped console pack {p}");
            }
            if l.packs.is_empty() {
                println!("No console packs yet. Add one with: kwezt-games console add skyrim");
            }
            for p in &l.packs {
                println!("{} ({} boons):", p.game, p.boons.len());
                for b in &p.boons {
                    println!("  {:<12} {:>5} Favor  {}", b.id, b.cost, b.name);
                }
            }
            println!("Starter packs: {}", consolepack::STARTERS.join(", "));
            Ok(())
        }
        "add" => {
            let name = args.get(1).ok_or_else(|| format!("name a starter pack: {}", consolepack::STARTERS.join(", ")))?;
            let names: Vec<&str> = if name == "all" { consolepack::STARTERS.to_vec() } else { vec![name.as_str()] };
            std::fs::create_dir_all(dir(ctx)).map_err(|e| e.to_string())?;
            for n in names {
                let pack = consolepack::starter(n).ok_or_else(|| format!("no starter pack called {n}. There are: {}", consolepack::STARTERS.join(", ")))?;
                let path = dir(ctx).join(format!("{}.json", kwezt_core::boons::slug(&pack.game)));
                std::fs::write(&path, serde_json::to_string_pretty(&pack).unwrap() + "\n").map_err(|e| e.to_string())?;
                println!("Added {} ({} boons): {}", pack.game, pack.boons.len(), path.display());
                if !pack.note.is_empty() {
                    println!("  Note: {}", pack.note);
                }
            }
            println!("They show up in the app's Shop under \"In your games\" while Kwezt runs in the background (kwezt-games start).");
            if let Some(p) = typing_problem() {
                println!("Before they can work: {p}.");
            }
            Ok(())
        }
        "check" => {
            match typing_problem() {
                Some(p) => println!("Typing into games: not possible yet: {p}."),
                None => println!("Typing into games: ready."),
            }
            for p in packs(ctx) {
                let state = match game_dir(&p) {
                    Some(d) => match consolepack::anti_cheat(&d) {
                        Some(ac) => format!("installed, has {ac}: refused"),
                        None => "installed".to_string(),
                    },
                    None => "not found in Steam".to_string(),
                };
                println!("{}: {state}", p.game);
            }
            Ok(())
        }
        "buy" => {
            // kwezt-games console buy <boon>: pay now, switch to the game, Kwezt types it in 5 s.
            let which = args.get(1).ok_or("name the boon, e.g. kwezt-games console buy gold (see kwezt-games console list)")?;
            let procs = blocklist::processes();
            let list = packs(ctx);
            let (pack, boon) = list
                .iter()
                .filter(|p| running(p, &procs).is_some())
                .find_map(|p| p.boons.iter().find(|b| b.id.eq_ignore_ascii_case(which)).map(|b| (p, b)))
                .ok_or_else(|| format!("no running game has a console boon called {which}"))?;
            if let Some(p) = typing_problem() {
                return Err(p);
            }
            let favor = balance(&ctx.ledger.events().map_err(|e| e.to_string())?).favor;
            if boon.cost > favor {
                return Err(format!("not enough Favor: {} costs {}, you have {favor}", boon.name, boon.cost));
            }
            println!("Switch to {} now (close its menus). Typing in 5 seconds...", pack.game);
            sleep(Duration::from_secs(5));
            if let Some(why) = not_now(pack, &procs) {
                return Err(format!("not typed, nothing paid: {why}"));
            }
            send(&pack.console, &boon.commands)?;
            ctx.ledger
                .append(&Event::new(&ctx.cfg.device_id, EventKind::FavorSpent { amount: boon.cost, reason: format!("Boon: {} ({})", boon.name, pack.game) }))
                .map_err(|e| e.to_string())?;
            println!("Boon typed: {}  -{} Favor (left: {})", boon.name, boon.cost, favor - boon.cost);
            Ok(())
        }
        "folder" | "where" => {
            println!("{}", dir(ctx).display());
            Ok(())
        }
        other => Err(format!("unknown console command \"{other}\". Use list, add <pack|all>, check, buy <boon> or folder")),
    }
}
