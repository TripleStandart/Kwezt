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

/// Windows scan codes for the keys packs may use (set 1, the physical key, so the layout does
/// not matter).
fn scan(key: &str) -> u16 {
    match key {
        "grave" | "asciitilde" | "asciicircum" | "dead_circumflex" => 0x29,
        "Escape" => 0x01,
        "Return" => 0x1C,
        "shift" => 0x2A,
        "ctrl" => 0x1D,
        "alt" => 0x38,
        k if k.starts_with('F') => match k[1..].parse::<u16>().unwrap_or(0) {
            n @ 1..=10 => 0x3A + n,
            11 => 0x57,
            12 => 0x58,
            _ => 0,
        },
        _ => 0,
    }
}

/// Scan codes of letters, digits and space on a US keyboard. Games with classic cheat codes (GTA,
/// Doom) read the keyboard directly and ignore typed Unicode text, so codes are sent as keys.
fn letter_scan(c: char) -> Option<u16> {
    const ROWS: [(&str, u16); 4] = [("1234567890", 0x02), ("qwertyuiop", 0x10), ("asdfghjkl", 0x1E), ("zxcvbnm", 0x2C)];
    let c = c.to_ascii_lowercase();
    if c == ' ' {
        return Some(0x39);
    }
    ROWS.iter().find_map(|(row, first)| row.find(c).map(|i| first + i as u16))
}

/// PowerShell lines that press a key with its modifiers (`alt+grave`): modifiers down, key, up.
fn win_combo(key: &str) -> String {
    let parts: Vec<&str> = key.split('+').collect();
    let Some((base, mods)) = parts.split_last() else { return String::new() };
    let mut s = String::new();
    for m in mods {
        s += &format!("[K.I]::Key({}, 8); ", scan(m));
    }
    s += &format!("[K.I]::Scan({}); ", scan(base));
    for m in mods.iter().rev() {
        s += &format!("[K.I]::Key({}, 10); ", scan(m));
    }
    s
}

/// The PowerShell script that types a boon on Windows (SendInput). Built as plain lines so tests
/// can read it.
fn windows_script(console: &Console, commands: &[String], ms: u128) -> String {
    let q = |s: &str| format!("'{}'", s.replace('\'', "''"));
    let mut body = String::new();
    if !console.open.is_empty() {
        body += &format!("{}\nStart-Sleep -Milliseconds {ms}\n", win_combo(&console.open));
    }
    for c in commands {
        if console.open.is_empty() {
            // Cheat codes: each letter as a key press.
            for ch in c.chars() {
                match letter_scan(ch) {
                    Some(sc) => body += &format!("[K.I]::Scan({sc}); Start-Sleep -Milliseconds 30\n"),
                    None => body += &format!("[K.I]::Text({}); Start-Sleep -Milliseconds 30\n", q(&ch.to_string())),
                }
            }
        } else {
            body += &format!("[K.I]::Text({}); Start-Sleep -Milliseconds 40\n", q(c));
        }
        if console.enter {
            body += "[K.I]::Scan(0x1C)\n";
        }
        body += &format!("Start-Sleep -Milliseconds {ms}\n");
    }
    if !console.close.is_empty() {
        body += &format!("{}\n", win_combo(&console.close));
    }
    format!(
        r#"Add-Type -Namespace K -Name I -MemberDefinition '
[StructLayout(LayoutKind.Sequential)] public struct KI {{ public ushort vk; public ushort sc; public uint fl; public uint t; public System.IntPtr x; }}
[StructLayout(LayoutKind.Explicit, Size=40)] public struct IN {{ [FieldOffset(0)] public uint type; [FieldOffset(8)] public KI k; }}
[DllImport("user32.dll")] public static extern uint SendInput(uint n, IN[] i, int s);
public static void Key(ushort sc, uint fl) {{ var a = new IN[1]; a[0].type = 1; a[0].k.sc = sc; a[0].k.fl = fl; SendInput(1, a, System.Runtime.InteropServices.Marshal.SizeOf(typeof(IN))); }}
public static void Scan(ushort sc) {{ Key(sc, 8); System.Threading.Thread.Sleep(20); Key(sc, 10); }}
public static void Text(string s) {{ foreach (char c in s) {{ Key((ushort)c, 4); Key((ushort)c, 6); System.Threading.Thread.Sleep(15); }} }}';
{body}"#
    )
}

/// The X11 name of the key left of 1 on this keyboard (`grave` on US, `dead_circumflex` on German):
/// xdotool presses keys by name, and a name the layout lacks would not reach games under Wine.
fn key_left_of_1() -> Option<String> {
    let out = Command::new("xmodmap").arg("-pke").stderr(Stdio::null()).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let line = text.lines().find(|l| l.split_whitespace().nth(1) == Some("49"))?;
    line.split('=').nth(1)?.split_whitespace().next().map(str::to_string)
}

/// A pack key as xdotool takes it: the key left of 1 named as this keyboard names it.
fn x11_key(key: &str) -> String {
    let parts: Vec<&str> = key.split('+').collect();
    let Some((base, mods)) = parts.split_last() else { return key.to_string() };
    let base = match *base {
        "grave" | "asciitilde" | "asciicircum" | "dead_circumflex" => key_left_of_1().unwrap_or_else(|| base.to_string()),
        b => b.to_string(),
    };
    mods.iter().map(|m| m.to_string()).chain([base]).collect::<Vec<_>>().join("+")
}

/// Opens the console (if the pack has one), types each command (with Enter unless the pack says
/// not to), closes it.
pub fn send(console: &Console, commands: &[String]) -> Result<(), String> {
    let wait = Duration::from_millis(console.delay_ms.max(50));
    if cfg!(windows) {
        let script = windows_script(console, commands, wait.as_millis());
        let ok = Command::new("powershell").args(["-NoProfile", "-Command", &script]).status().map_err(|e| e.to_string())?.success();
        return if ok { Ok(()) } else { Err("typing with SendInput failed".into()) };
    }
    if !console.open.is_empty() {
        sh(&["key", "--clearmodifiers", &x11_key(&console.open)])?;
        sleep(wait);
    }
    for c in commands {
        // Cheat codes go a little slower, so games that read the keyboard each frame see every key.
        let delay = if console.open.is_empty() { "60" } else { "25" };
        sh(&["type", "--clearmodifiers", "--delay", delay, "--", c])?;
        if console.enter {
            sleep(Duration::from_millis(40));
            sh(&["key", "--clearmodifiers", "Return"])?;
        }
        sleep(wait);
    }
    if !console.close.is_empty() {
        sh(&["key", "--clearmodifiers", &x11_key(&console.close)])?;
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
            println!("Starter packs (kwezt-games console add <name>): {}", consolepack::STARTERS.join(", "));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_script_presses_combos_and_types_codes_as_keys() {
        let console = Console { open: "alt+grave".into(), close: String::new(), delay_ms: 100, enter: true };
        let s = windows_script(&console, &["campaign.add_gold_to_hero 1000".into()], 100);
        assert!(s.contains("[K.I]::Key(56, 8); [K.I]::Scan(41); [K.I]::Key(56, 10);"));
        assert!(s.contains("[K.I]::Text('campaign.add_gold_to_hero 1000')") && s.contains("Scan(0x1C)"));
        let codes = Console { open: String::new(), close: String::new(), delay_ms: 100, enter: false };
        let s = windows_script(&codes, &["HESOYAM".into()], 100);
        assert!(s.contains("[K.I]::Scan(35)"), "H is scan code 0x23");
        assert!(!s.contains("Scan(0x1C)") && !s.contains("Text('HESOYAM')"));
        assert_eq!(letter_scan('q'), Some(0x10));
        assert_eq!(letter_scan('M'), Some(0x32));
        assert_eq!(letter_scan('0'), Some(0x0B));
    }
}
