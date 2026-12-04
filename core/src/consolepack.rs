//! Console packs: boons for PC games that have their own console (Skyrim, Fallout, Oblivion,
//! Half-Life 2, ...). A boon is a list of the game's own console commands; the helper opens the
//! console, types them and closes it, like the player would. No memory editing, no trainers.
//!
//! ```json
//! {
//!   "game": "Skyrim Special Edition",
//!   "steam_appid": "489830",
//!   "process": ["SkyrimSE.exe"],
//!   "console": { "open": "grave", "close": "grave" },
//!   "note": "Console commands do not touch your save beyond what they give.",
//!   "boons": [ { "id": "gold", "name": "500 gold", "cost": 40, "commands": ["player.additem f 500"] } ]
//! }
//! ```
//!
//! Key names are X11 key names (`grave` is the key left of 1, `F1`, `Return`, ...), optionally with
//! `shift+`, `ctrl+` or `alt+` in front (`alt+grave`). A pack with no console key (`"open": ""`)
//! is for games with classic cheat codes: the text is typed straight into the game, and with
//! `"enter": false` no Enter follows. Packs are for single-player games only; the helper refuses a
//! game whose folder holds an anti-cheat.
//!
//! The starter packs are the JSON files in `core/packs/console/`, built into the program. How to
//! write one for another game: `games/PACKS.md`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

fn default_delay() -> u64 {
    150
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Console {
    /// The key that opens the console; empty = no console, the text is typed into the game.
    #[serde(default)]
    pub open: String,
    /// The key that closes it (often the same); empty = leave it to Escape.
    #[serde(default)]
    pub close: String,
    /// Wait after opening and between commands, in milliseconds.
    #[serde(default = "default_delay")]
    pub delay_ms: u64,
    /// Press Enter after each command (false for cheat codes, which take effect as typed).
    #[serde(default = "yes")]
    pub enter: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Boon {
    pub id: String,
    pub name: String,
    pub cost: i64,
    pub commands: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pack {
    pub game: String,
    #[serde(default)]
    pub steam_appid: Option<String>,
    /// Program names of the running game (also found inside a Proton command line).
    pub process: Vec<String>,
    pub console: Console,
    #[serde(default)]
    pub note: String,
    pub boons: Vec<Boon>,
}

/// Keys a pack may name. Kept small and known, so a pack cannot send odd key combinations.
/// `grave`, `asciitilde`, `asciicircum` and `dead_circumflex` all mean the key left of 1.
pub const KEYS: [&str; 18] = [
    "grave", "asciitilde", "asciicircum", "dead_circumflex", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "Escape", "Return",
];

/// Modifiers a key may have in front, as in `alt+grave` or `shift+Return`.
pub const MODIFIERS: [&str; 3] = ["shift", "ctrl", "alt"];

/// Whether a key name is allowed: one of `KEYS`, with up to three different `MODIFIERS` in front.
pub fn key_ok(k: &str) -> bool {
    let parts: Vec<&str> = k.split('+').collect();
    let Some((base, mods)) = parts.split_last() else { return false };
    KEYS.contains(base) && mods.iter().all(|m| MODIFIERS.contains(m)) && mods.iter().enumerate().all(|(i, m)| !mods[..i].contains(m))
}

impl Pack {
    pub fn validate(&self) -> Result<(), String> {
        if self.process.iter().all(|p| p.trim().is_empty()) {
            return Err(format!("{}: name the game's program in \"process\"", self.game));
        }
        for k in [&self.console.open, &self.console.close] {
            if !k.is_empty() && !key_ok(k) {
                return Err(format!("{}: unknown key \"{k}\" (use one of {}, optionally with shift+, ctrl+ or alt+ in front)", self.game, KEYS.join(", ")));
            }
        }
        for b in &self.boons {
            if b.cost <= 0 {
                return Err(format!("{}: boon {} needs a cost above 0", self.game, b.id));
            }
            if b.commands.is_empty() {
                return Err(format!("{}: boon {} has no commands", self.game, b.id));
            }
            if b.commands.iter().any(|c| c.trim().is_empty() || c.contains(['\n', '\r']) || c.len() > 200) {
                return Err(format!("{}: boon {} has an empty, multi-line or very long command", self.game, b.id));
            }
        }
        Ok(())
    }

    /// Whether a running program is this game (its name, or its Proton/Wine command line).
    pub fn is_process(&self, exe_name: &str, cmdline: &str) -> bool {
        let cmd = cmdline.to_lowercase();
        let exe = exe_name.to_lowercase();
        self.process.iter().filter(|p| !p.trim().is_empty()).any(|p| {
            let p = p.to_lowercase();
            exe == p || exe == p.trim_end_matches(".exe") || names_program(&cmd, &p)
        })
    }
}

/// Whether a command line names the program as a whole file name: after a path separator,
/// quote, space or the start, and followed by the end, a quote or a space. So
/// `...\Skyrim Special Edition\SkyrimSE.exe` counts, `notes-about-SkyrimSE.exe.txt` does not.
fn names_program(cmd: &str, p: &str) -> bool {
    let mut from = 0;
    while let Some(i) = cmd[from..].find(p) {
        let start = from + i;
        let end = start + p.len();
        let before = cmd[..start].chars().next_back();
        let after = cmd[end..].chars().next();
        if before.is_none_or(|c| matches!(c, '/' | '\\' | ' ' | '"' | '\'')) && after.is_none_or(|c| matches!(c, ' ' | '"' | '\'')) {
            return true;
        }
        from = start + 1;
        while !cmd.is_char_boundary(from) {
            from += 1;
        }
    }
    false
}

/// Every console boon as a shop item (kind `game`), like the retro boons.
pub fn shop_entries(packs: &[Pack]) -> Vec<serde_json::Value> {
    packs
        .iter()
        .flat_map(|p| {
            p.boons.iter().map(move |b| {
                let note = if p.note.is_empty() { String::new() } else { format!(" {}", p.note) };
                serde_json::json!({
                    "id": shop_id(p, b),
                    "name": format!("{} ({})", b.name, p.game),
                    "kind": "game",
                    "cost": b.cost,
                    "minutes": 0,
                    "note": if p.console.open.is_empty() {
                        format!("Kwezt types the cheat code into {} the next time the game is in front on your computer.{note}", p.game)
                    } else {
                        format!("Kwezt types it into {}'s console the next time the game is in front on your computer.{note}", p.game)
                    },
                })
            })
        })
        .collect()
}

pub fn shop_id(p: &Pack, b: &Boon) -> String {
    format!("boon:{}:{}", crate::boons::slug(&p.game), b.id)
}

pub fn by_shop_id<'a>(packs: &'a [Pack], id: &str) -> Option<(&'a Pack, &'a Boon)> {
    packs.iter().find_map(|p| p.boons.iter().find(|b| shop_id(p, b) == id).map(|b| (p, b)))
}

/// Names an anti-cheat found in a game folder, if any: such games are never touched.
pub fn anti_cheat(dir: &Path) -> Option<&'static str> {
    let entries = fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let n = e.file_name().to_string_lossy().to_lowercase();
        if n.contains("easyanticheat") {
            return Some("EasyAntiCheat");
        }
        if n.contains("battleye") || n.starts_with("beservice") {
            return Some("BattlEye");
        }
        if n.contains("vanguard") || n.contains("xigncode") || n.contains("nprotect") || n.contains("gameguard") {
            return Some("an anti-cheat");
        }
    }
    None
}

pub struct Loaded {
    pub packs: Vec<Pack>,
    pub problems: Vec<String>,
}

pub fn load_dir(dir: &Path) -> Loaded {
    let mut out = Loaded { packs: Vec::new(), problems: Vec::new() };
    let Ok(entries) = fs::read_dir(dir) else { return out };
    let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json")).collect();
    paths.sort();
    for p in paths {
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        match fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Pack>(&t).map_err(|e| e.to_string())) {
            Ok(pack) => match pack.validate() {
                Ok(()) => out.packs.push(pack),
                Err(e) => out.problems.push(format!("{name}: {e}")),
            },
            Err(e) => out.problems.push(format!("{name}: {e}")),
        }
    }
    out
}

/// The starter packs, built in from `core/packs/console/<name>.json`. To add one: drop the JSON
/// file there and add a line here (see games/PACKS.md).
const BUILT_IN: [(&str, &str); 20] = [
    ("skyrim", include_str!("../packs/console/skyrim.json")),
    ("fallout4", include_str!("../packs/console/fallout4.json")),
    ("falloutnv", include_str!("../packs/console/falloutnv.json")),
    ("fallout3", include_str!("../packs/console/fallout3.json")),
    ("oblivion", include_str!("../packs/console/oblivion.json")),
    ("oblivionremastered", include_str!("../packs/console/oblivionremastered.json")),
    ("morrowind", include_str!("../packs/console/morrowind.json")),
    ("hl2", include_str!("../packs/console/hl2.json")),
    ("gothic1", include_str!("../packs/console/gothic1.json")),
    ("gothic2", include_str!("../packs/console/gothic2.json")),
    ("gothic3", include_str!("../packs/console/gothic3.json")),
    ("valheim", include_str!("../packs/console/valheim.json")),
    ("subnautica", include_str!("../packs/console/subnautica.json")),
    ("bannerlord", include_str!("../packs/console/bannerlord.json")),
    ("gta3", include_str!("../packs/console/gta3.json")),
    ("gtavc", include_str!("../packs/console/gtavc.json")),
    ("gtasa", include_str!("../packs/console/gtasa.json")),
    ("doom", include_str!("../packs/console/doom.json")),
    ("witcher3", include_str!("../packs/console/witcher3.json")),
    ("cyberpunk", include_str!("../packs/console/cyberpunk.json")),
];

pub const STARTERS: [&str; 20] = {
    let mut names = [""; 20];
    let mut i = 0;
    while i < BUILT_IN.len() {
        names[i] = BUILT_IN[i].0;
        i += 1;
    }
    names
};

/// A starter pack by its name (the JSON file name without `.json`).
pub fn starter(name: &str) -> Option<Pack> {
    let name = name.to_lowercase();
    BUILT_IN.iter().find(|(n, _)| *n == name).and_then(|(_, text)| serde_json::from_str(text).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starters_are_valid_and_listed_in_the_shop() {
        let mut games = std::collections::HashSet::new();
        for s in STARTERS {
            let p = starter(s).unwrap_or_else(|| panic!("starter {s} does not load"));
            p.validate().unwrap();
            assert!(games.insert(crate::boons::slug(&p.game)), "two starters for {}", p.game);
        }
        let gta = starter("gtasa").unwrap();
        assert!(gta.console.open.is_empty() && !gta.console.enter);
        assert!(shop_entries(std::slice::from_ref(&gta))[0]["note"].as_str().unwrap().contains("cheat code"));
        assert!(starter("skyrim").unwrap().console.enter);
        let template: Pack = serde_json::from_str(include_str!("../../games/console-pack-template.json")).unwrap();
        template.validate().unwrap();
        let packs = vec![starter("skyrim").unwrap()];
        let e = shop_entries(&packs);
        assert_eq!(e[0]["id"], "boon:skyrim-special-edition:gold");
        assert_eq!(by_shop_id(&packs, "boon:skyrim-special-edition:heal").unwrap().1.commands.len(), 3);
    }

    #[test]
    fn finds_the_game_also_under_proton() {
        let p = starter("skyrim").unwrap();
        assert!(p.is_process("SkyrimSE.exe", ""));
        assert!(p.is_process("wine64-preloader", "Z:\\home\\me\\.steam\\steamapps\\common\\Skyrim Special Edition\\SkyrimSE.exe"));
        assert!(!p.is_process("firefox", "/usr/lib/firefox/firefox"));
        assert!(!p.is_process("gedit", "gedit /home/me/notes-SkyrimSE.exe.txt"));
        assert!(p.is_process("wine", "\"C:\\Games\\SkyrimSE.exe\" -foo"));
        let hl2 = starter("hl2").unwrap();
        assert!(hl2.is_process("hl2_linux", "./hl2_linux -game hl2"));
    }

    #[test]
    fn rejects_bad_packs_and_spots_anti_cheat() {
        let mut p = starter("fallout4").unwrap();
        p.console.open = "ctrl+alt+Delete".into();
        assert!(p.validate().is_err());
        p.console.open = "alt+alt+grave".into();
        assert!(p.validate().is_err());
        p.console.open = "alt+grave".into();
        assert!(p.validate().is_ok());
        p.console.open = String::new();
        assert!(p.validate().is_ok(), "no console key: typed cheat codes");
        let mut p = starter("fallout4").unwrap();
        p.boons[0].commands = vec!["a\nb".into()];
        assert!(p.validate().is_err());
        let dir = std::env::temp_dir().join(format!("kwezt-ac-{}", std::process::id()));
        fs::create_dir_all(dir.join("EasyAntiCheat")).unwrap();
        assert_eq!(anti_cheat(&dir), Some("EasyAntiCheat"));
        fs::remove_dir_all(&dir).ok();
        assert_eq!(anti_cheat(&std::env::temp_dir().join("no-such-dir-kwezt")), None);
    }
}
