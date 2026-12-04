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
//! Key names are X11 key names (`grave` is the key left of 1, `F1`, `Return`, ...). Packs are for
//! single-player games only; the helper refuses a game whose folder holds an anti-cheat.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

fn default_delay() -> u64 {
    150
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Console {
    /// The key that opens the console.
    pub open: String,
    /// The key that closes it (often the same); empty = leave it to Escape.
    #[serde(default)]
    pub close: String,
    /// Wait after opening and between commands, in milliseconds.
    #[serde(default = "default_delay")]
    pub delay_ms: u64,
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
pub const KEYS: [&str; 16] = ["grave", "asciitilde", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "Escape", "Return"];

impl Pack {
    pub fn validate(&self) -> Result<(), String> {
        if self.process.iter().all(|p| p.trim().is_empty()) {
            return Err(format!("{}: name the game's program in \"process\"", self.game));
        }
        for k in [&self.console.open, &self.console.close] {
            if !k.is_empty() && !KEYS.contains(&k.as_str()) {
                return Err(format!("{}: unknown key \"{k}\" (use one of {})", self.game, KEYS.join(", ")));
            }
        }
        if self.console.open.is_empty() {
            return Err(format!("{}: say which key opens the console", self.game));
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
                    "note": format!("Kwezt types it into {}'s console the next time the game is in front on your computer.{note}", p.game),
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

pub const STARTERS: [&str; 5] = ["skyrim", "fallout4", "falloutnv", "oblivion", "hl2"];

/// Starter packs. Item codes are the games' own (0000000F is gold or caps, 0000000A lockpicks or
/// bobby pins, 00023736 a Fallout 4 Stimpak, 00015169 a New Vegas Stimpak).
pub fn starter(name: &str) -> Option<Pack> {
    let text = match name.to_lowercase().as_str() {
        "skyrim" => SKYRIM,
        "fallout4" | "fo4" => FALLOUT4,
        "falloutnv" | "newvegas" | "fnv" => FALLOUTNV,
        "oblivion" => OBLIVION,
        "hl2" | "halflife2" => HL2,
        _ => return None,
    };
    serde_json::from_str(text).ok()
}

const SKYRIM: &str = r#"{
  "game": "Skyrim Special Edition", "steam_appid": "489830", "process": ["SkyrimSE.exe"],
  "console": { "open": "grave", "close": "grave" },
  "note": "Close menus first; it works while you walk around.",
  "boons": [
    { "id": "gold", "name": "500 gold", "cost": 40, "commands": ["player.additem f 500"] },
    { "id": "lockpicks", "name": "10 lockpicks", "cost": 15, "commands": ["player.additem a 10"] },
    { "id": "heal", "name": "Full health, magicka and stamina", "cost": 20,
      "commands": ["player.restoreav health 10000", "player.restoreav magicka 10000", "player.restoreav stamina 10000"] },
    { "id": "carry", "name": "+25 carry weight (keeps)", "cost": 80, "commands": ["player.modav carryweight 25"] }
  ]
}"#;

const FALLOUT4: &str = r#"{
  "game": "Fallout 4", "steam_appid": "377160", "process": ["Fallout4.exe"],
  "console": { "open": "grave", "close": "grave" },
  "note": "Close menus first; it works while you walk around.",
  "boons": [
    { "id": "caps", "name": "500 caps", "cost": 40, "commands": ["player.additem f 500"] },
    { "id": "stimpaks", "name": "5 Stimpaks", "cost": 25, "commands": ["player.additem 23736 5"] },
    { "id": "bobbypins", "name": "10 bobby pins", "cost": 15, "commands": ["player.additem a 10"] },
    { "id": "heal", "name": "Full health", "cost": 20, "commands": ["player.restoreav health 10000"] }
  ]
}"#;

const FALLOUTNV: &str = r#"{
  "game": "Fallout New Vegas", "steam_appid": "22380", "process": ["FalloutNV.exe"],
  "console": { "open": "grave", "close": "grave" },
  "note": "Close menus first; it works while you walk around.",
  "boons": [
    { "id": "caps", "name": "500 caps", "cost": 40, "commands": ["player.additem f 500"] },
    { "id": "stimpaks", "name": "5 Stimpaks", "cost": 25, "commands": ["player.additem 15169 5"] },
    { "id": "heal", "name": "Full health", "cost": 20, "commands": ["player.restoreav health 10000"] }
  ]
}"#;

const OBLIVION: &str = r#"{
  "game": "Oblivion", "steam_appid": "22330", "process": ["Oblivion.exe"],
  "console": { "open": "grave", "close": "grave" },
  "note": "For the original Oblivion (not the Remastered). Close menus first.",
  "boons": [
    { "id": "gold", "name": "500 gold", "cost": 40, "commands": ["player.additem f 500"] },
    { "id": "lockpicks", "name": "10 lockpicks", "cost": 15, "commands": ["player.additem a 10"] }
  ]
}"#;

const HL2: &str = r#"{
  "game": "Half-Life 2", "steam_appid": "220", "process": ["hl2.exe", "hl2_linux"],
  "console": { "open": "grave", "close": "grave" },
  "note": "Needs the developer console on (Options > Keyboard > Advanced, or launch option -console). These use sv_cheats, which turns off achievements until you load a save or restart.",
  "boons": [
    { "id": "health", "name": "Two health kits", "cost": 20, "commands": ["sv_cheats 1", "give item_healthkit", "give item_healthkit", "sv_cheats 0"] },
    { "id": "ammo", "name": "All weapons and full ammo", "cost": 80, "commands": ["sv_cheats 1", "impulse 101", "sv_cheats 0"] }
  ]
}"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starters_are_valid_and_listed_in_the_shop() {
        for s in STARTERS {
            starter(s).unwrap().validate().unwrap();
        }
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
