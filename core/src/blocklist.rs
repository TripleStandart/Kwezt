//! The block list: programs Kwezt keeps from starting while games are locked (Debt at the
//! limit, or no playtime in playtime mode). Works for any program, not only Steam games.
//!
//! - `detect()` finds candidates: the Steam client, every installed Steam game, and desktop
//!   apps whose launcher says they are games (Categories=Game). Nothing is added on its own:
//!   the person confirms what goes on the list (their rule, 2026-12-03).
//! - `Guard` looks at running programs every few seconds. While locked, a listed program that
//!   *starts* is closed again at once. A program that was already running when the lock began
//!   is never closed (no lost progress); it only gets reminders.

use crate::steam_gate;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Stable id: `steam`, `steam:<appid>`, `app:<desktop file name>`, or `custom:<name>`.
    pub id: String,
    pub name: String,
    /// A process matches if its program file name is one of these (case-insensitive) ...
    #[serde(default)]
    pub exe_names: Vec<String>,
    /// ... or its command line contains one of these.
    #[serde(default)]
    pub cmd_contains: Vec<String>,
}

impl Entry {
    pub fn matches(&self, p: &Proc) -> bool {
        self.exe_names.iter().any(|n| n.eq_ignore_ascii_case(&p.exe_name))
            || self.cmd_contains.iter().any(|c| !c.is_empty() && p.cmdline.contains(c.as_str()))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BlockList {
    #[serde(default)]
    pub entries: Vec<Entry>,
}

impl BlockList {
    pub fn load(path: &Path) -> Result<BlockList, String> {
        match std::fs::read_to_string(path) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{} is damaged: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BlockList::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self).unwrap()).map_err(|e| e.to_string())
    }

    pub fn has(&self, id: &str) -> bool {
        self.entries.iter().any(|e| e.id == id)
    }

    /// Adds entries not on the list yet. Returns how many were new.
    pub fn add(&mut self, new: impl IntoIterator<Item = Entry>) -> usize {
        let mut n = 0;
        for e in new {
            if !self.has(&e.id) {
                self.entries.push(e);
                n += 1;
            }
        }
        n
    }
}

/// One running program.
#[derive(Debug, Clone, PartialEq)]
pub struct Proc {
    pub pid: u32,
    /// File name of the program (`steam`, `hl2_linux`, `Game.exe`).
    pub exe_name: String,
    /// The whole command line, arguments separated by spaces.
    pub cmdline: String,
}

// ---------------------------------------------------------------------------------------------
// Finding candidates

/// The Steam client itself (blocking it means Steam cannot even open while locked).
pub fn steam_client() -> Entry {
    Entry {
        id: "steam".into(),
        name: "Steam (the app itself)".into(),
        exe_names: vec!["steam".into(), "steam.exe".into()],
        cmd_contains: vec!["com.valvesoftware.Steam".into()],
    }
}

pub fn steam_game(g: &steam_gate::Game) -> Entry {
    let dir = g.dir.to_string_lossy().to_string();
    Entry { id: format!("steam:{}", g.appid), name: g.name.clone(), exe_names: vec![], cmd_contains: vec![format!("{dir}{}", std::path::MAIN_SEPARATOR)] }
}

/// Candidates on this computer: Steam (if installed), its games, and desktop games.
pub fn detect() -> Vec<Entry> {
    let mut out = Vec::new();
    let roots = steam_gate::steam_roots();
    if !roots.is_empty() || steam_gate::flatpak_steam().is_some() {
        out.push(steam_client());
    }
    let mut seen = HashSet::new();
    for r in roots.iter().cloned().chain(steam_gate::flatpak_steam()) {
        for g in steam_gate::installed_games(&r) {
            if seen.insert(g.appid.clone()) {
                out.push(steam_game(&g));
            }
        }
    }
    for dir in desktop_dirs() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "desktop")).collect();
        files.sort();
        for f in files {
            if let Some(e) = std::fs::read_to_string(&f).ok().and_then(|t| desktop_game(&t, &f)) {
                if !out.iter().any(|o: &Entry| o.id == e.id) {
                    out.push(e);
                }
            }
        }
    }
    out
}

fn desktop_dirs() -> Vec<PathBuf> {
    if let Some(d) = std::env::var_os("KWEZT_APPS_DIR") {
        return vec![PathBuf::from(d)];
    }
    let mut v = vec![PathBuf::from("/usr/share/applications"), PathBuf::from("/usr/local/share/applications"), PathBuf::from("/var/lib/flatpak/exports/share/applications")];
    if let Some(h) = dirs::home_dir() {
        v.push(h.join(".local/share/applications"));
        v.push(h.join(".local/share/flatpak/exports/share/applications"));
    }
    v
}

/// A game from a `.desktop` launcher, or None if the launcher is not a game (or is a Steam game
/// shortcut, which the Steam part already covers).
pub fn desktop_game(text: &str, file: &Path) -> Option<Entry> {
    let mut in_entry = false;
    let mut kv: HashMap<&str, &str> = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if in_entry {
            if let Some((k, v)) = line.split_once('=') {
                kv.entry(k.trim()).or_insert(v.trim());
            }
        }
    }
    if kv.get("Type").is_some_and(|t| *t != "Application") || kv.get("NoDisplay") == Some(&"true") || kv.get("Hidden") == Some(&"true") {
        return None;
    }
    let cats = kv.get("Categories")?;
    if !cats.split(';').any(|c| c == "Game") {
        return None;
    }
    let exec = kv.get("Exec")?;
    if exec.contains("steam://") {
        return None;
    }
    let name = kv.get("Name").unwrap_or(&"?").to_string();
    let stem = file.file_stem()?.to_string_lossy().to_string();
    let mut words = exec.split_whitespace().filter(|w| !w.contains('=') || w.starts_with('/'));
    let first = words.next()?.trim_matches('"');
    let (exe_names, cmd_contains) = if first.ends_with("flatpak") {
        // flatpak run [options] org.example.Game: the app id shows in the sandbox's command line.
        let id = exec.split_whitespace().filter(|w| !w.starts_with('-') && w.contains('.') && !w.contains('/')).last().unwrap_or(&stem).to_string();
        (vec![], vec![id])
    } else {
        let base = Path::new(first).file_name()?.to_string_lossy().to_string();
        (vec![base], vec![])
    };
    Some(Entry { id: format!("app:{stem}"), name, exe_names, cmd_contains })
}

// ---------------------------------------------------------------------------------------------
// Watching running programs

/// Running programs (Linux: /proc; Windows: tasklist, program names only).
pub fn processes() -> Vec<Proc> {
    if cfg!(windows) {
        let out = std::process::Command::new("tasklist").args(["/fo", "csv", "/nh"]).output();
        return out
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .filter_map(|l| {
                        let cols: Vec<&str> = l.split("\",\"").map(|c| c.trim_matches('"')).collect();
                        Some(Proc { pid: cols.get(1)?.parse().ok()?, exe_name: cols.first()?.to_string(), cmdline: String::new() })
                    })
                    .collect()
            })
            .unwrap_or_default();
    }
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let pid: u32 = e.file_name().to_str()?.parse().ok()?;
            let raw = std::fs::read(e.path().join("cmdline")).ok()?;
            if raw.is_empty() {
                return None; // kernel thread
            }
            let cmdline = String::from_utf8_lossy(&raw).replace('\0', " ").trim().to_string();
            let exe_name = std::fs::read_link(e.path().join("exe"))
                .ok()
                .and_then(|p| p.file_name().map(|f| f.to_string_lossy().to_string()))
                .unwrap_or_else(|| cmdline.split(' ').next().and_then(|a| Path::new(a).file_name()).map(|f| f.to_string_lossy().to_string()).unwrap_or_default());
            Some(Proc { pid, exe_name, cmdline })
        })
        .collect()
}

/// What the guard decided for one look at the running programs.
#[derive(Debug, Default, PartialEq)]
pub struct Verdict {
    /// Started while locked: close these (pid, name of the list entry).
    pub stop: Vec<(u32, String)>,
    /// Already running when the lock began: names to remind about.
    pub running: Vec<String>,
}

/// Remembers which listed programs it has seen, so only new starts are stopped.
#[derive(Debug, Default)]
pub struct Guard {
    seen: Option<HashSet<u32>>,
}

impl Guard {
    pub fn check(&mut self, procs: &[Proc], list: &BlockList, locked: bool) -> Verdict {
        let me = std::process::id();
        let matched: Vec<(u32, &Entry)> = procs.iter().filter(|p| p.pid != me && !p.cmdline.contains("kwezt-games")).filter_map(|p| list.entries.iter().find(|e| e.matches(p)).map(|e| (p.pid, e))).collect();
        let now: HashSet<u32> = matched.iter().map(|(p, _)| *p).collect();
        let mut v = Verdict::default();
        // The first look only learns what is running: nothing that ran before Kwezt is closed.
        if let Some(seen) = &self.seen {
            if locked {
                for (pid, e) in &matched {
                    if seen.contains(pid) {
                        if !v.running.contains(&e.name) {
                            v.running.push(e.name.clone());
                        }
                    } else {
                        v.stop.push((*pid, e.name.clone()));
                    }
                }
            }
        }
        let stopped: HashSet<u32> = v.stop.iter().map(|(p, _)| *p).collect();
        self.seen = Some(now.difference(&stopped).copied().collect());
        v
    }
}

/// Closes a program (asks it to quit; Steam games get the same signal as closing the window).
pub fn stop(pid: u32) {
    if cfg!(windows) {
        let _ = std::process::Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).output();
    } else {
        let _ = std::process::Command::new("kill").arg(pid.to_string()).status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, exe: &str, cmd: &str) -> Proc {
        Proc { pid, exe_name: exe.into(), cmdline: cmd.into() }
    }

    #[test]
    fn desktop_games_are_found() {
        let f = Path::new("/usr/share/applications/supertux2.desktop");
        let e = desktop_game("[Desktop Entry]\nType=Application\nName=SuperTux\nExec=supertux2 %U\nCategories=Game;ArcadeGame;\n", f).unwrap();
        assert_eq!((e.id.as_str(), e.name.as_str(), e.exe_names.clone()), ("app:supertux2", "SuperTux", vec!["supertux2".to_string()]));
        let f = Path::new("/var/lib/flatpak/exports/share/applications/net.veloren.airshipper.desktop");
        let e = desktop_game("[Desktop Entry]\nName=Airshipper\nExec=/usr/bin/flatpak run --branch=stable --arch=x86_64 --command=airshipper net.veloren.airshipper\nCategories=Game;\n", f).unwrap();
        assert_eq!(e.cmd_contains, vec!["net.veloren.airshipper".to_string()]);
        assert!(desktop_game("[Desktop Entry]\nName=Gimp\nExec=gimp\nCategories=Graphics;\n", f).is_none(), "not a game");
        assert!(desktop_game("[Desktop Entry]\nName=Portal\nExec=steam steam://rungameid/400\nCategories=Game;\n", f).is_none(), "Steam shortcuts are covered by the Steam part");
        let e = desktop_game("[Desktop Entry]\nName=Env\nExec=env FOO=1 /opt/game/run.sh\nCategories=Game;\n[Desktop Action x]\nExec=other\n", f).unwrap();
        assert_eq!(e.exe_names, vec!["env".to_string()], "first word that is not a VAR=value");
    }

    #[test]
    fn guard_stops_only_new_starts_while_locked() {
        let game = steam_game(&steam_gate::Game { appid: "620".into(), name: "Portal 2".into(), dir: PathBuf::from("/s/steamapps/common/Portal 2") });
        let mut list = BlockList::default();
        assert_eq!(list.add([steam_client(), game.clone(), game]), 2, "no duplicates");
        let mut g = Guard::default();
        let running = vec![p(10, "steam", "/home/me/.steam/ubuntu12_32/steam -silent")];
        assert_eq!(g.check(&running, &list, true), Verdict::default(), "first look closes nothing");
        assert_eq!(g.check(&running, &list, true).running, vec!["Steam (the app itself)".to_string()], "already running: only reminded");
        let mut more = running.clone();
        // The game folder ends in this system's separator ("\\" on Windows).
        more.push(p(11, "portal2_linux", &format!("/s/steamapps/common/Portal 2{}portal2_linux -game portal2", std::path::MAIN_SEPARATOR)));
        more.push(p(12, "bash", "bash"));
        assert_eq!(g.check(&more, &list, true).stop, vec![(11, "Portal 2".to_string())], "a new start while locked is closed");
        let mut g = Guard::default();
        g.check(&[], &list, false);
        assert!(g.check(&more, &list, false).stop.is_empty(), "nothing is closed while unlocked");
        assert!(g.check(&more, &list, true).stop.is_empty(), "started while unlocked, then locked: kept");
    }
}
