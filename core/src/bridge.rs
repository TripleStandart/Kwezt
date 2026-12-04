//! Mod bridges: boons for games that have a mod loader but no console (Luanti, Balatro, later
//! Stardew, Terraria, the Taskbound mods...). Kwezt and a small mod inside the game talk through
//! two plain files in a folder the game's mod can read and write:
//!
//! * `kwezt_boons.json` (written by Kwezt): the boons bought and not yet given,
//!   `{"version": 1, "game": "Luanti", "boons": [{"ticket": "<bought event id>", "boon": "diamonds", "name": "5 diamonds"}]}`
//! * `kwezt_claims.txt` (written by the mod): one ticket per line for each boon the mod gave.
//!
//! Kwezt reads the claims, marks those boons claimed in the ledger and rewrites the boons file.
//! The mod decides what a boon id means in its game (which items to give). The format is the same
//! for every game, so a mod in any language needs only to read JSON and append a line.
//! How to write a bridge mod for another game: `games/PACKS.md`.
//!
//! ```json
//! { "game": "Luanti", "folder": "~/.minetest/worlds/MyWorld",
//!   "note": "Single player only.",
//!   "boons": [ { "id": "diamonds", "name": "5 diamonds", "cost": 40 } ] }
//! ```

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const BOONS_FILE: &str = "kwezt_boons.json";
pub const CLAIMS_FILE: &str = "kwezt_claims.txt";
/// Kwezt's numbers for a mod to show (Favor, Debt, level, buffs, today's quests). Read-only for the mod.
pub const STATE_FILE: &str = "kwezt_state.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Boon {
    pub id: String,
    pub name: String,
    pub cost: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pack {
    pub game: String,
    /// The folder the game's mod reads and writes (a Luanti world, Balatro's save folder). `~`
    /// means the home folder. Empty in a starter pack until `kwezt-games bridge add` sets it.
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub note: String,
    pub boons: Vec<Boon>,
}

/// One boon handed to the mod.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ticket {
    pub ticket: String,
    pub boon: String,
    pub name: String,
}

impl Pack {
    pub fn validate(&self) -> Result<(), String> {
        if self.folder.trim().is_empty() {
            return Err(format!("{}: say which folder the mod uses in \"folder\"", self.game));
        }
        for b in &self.boons {
            if b.cost <= 0 {
                return Err(format!("{}: boon {} needs a cost above 0", self.game, b.id));
            }
            if b.id.is_empty() || !b.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                return Err(format!("{}: boon id \"{}\" may only use letters, digits, - and _", self.game, b.id));
            }
        }
        Ok(())
    }

    /// The folder with `~` expanded.
    pub fn dir(&self) -> PathBuf {
        crate::logwatch::expand_home(self.folder.trim())
    }
}

pub fn shop_id(p: &Pack, b: &Boon) -> String {
    format!("boon:{}:{}", crate::boons::slug(&p.game), b.id)
}

pub fn by_shop_id<'a>(packs: &'a [Pack], id: &str) -> Option<(&'a Pack, &'a Boon)> {
    packs.iter().find_map(|p| p.boons.iter().find(|b| shop_id(p, b) == id).map(|b| (p, b)))
}

/// Every bridge boon as a shop item (kind `game`).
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
                    "note": format!("The Kwezt mod in {} gives it to you the next time you play, while Kwezt runs on your computer.{note}", p.game),
                })
            })
        })
        .collect()
}

fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

/// Writes the boons file for the mod, only when it changed. Returns whether it wrote.
pub fn write_boons(p: &Pack, tickets: &[Ticket]) -> std::io::Result<bool> {
    let dir = p.dir();
    if !dir.is_dir() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, format!("folder {} does not exist", dir.display())));
    }
    let text = serde_json::to_string_pretty(&serde_json::json!({ "version": 1, "game": p.game, "boons": tickets })).unwrap() + "\n";
    let path = dir.join(BOONS_FILE);
    if fs::read_to_string(&path).ok().as_deref() == Some(text.as_str()) {
        return Ok(false);
    }
    write_atomic(&path, &text)?;
    Ok(true)
}

/// Writes the state file for the mod to show: the HUD's numbers plus `version` and `updated_ms`, so a
/// mod can hide old numbers when Kwezt stops running. Skipped quietly when the folder is gone.
pub fn write_state(p: &Pack, state: &serde_json::Value, now_ms: i64) -> std::io::Result<()> {
    let dir = p.dir();
    if !dir.is_dir() {
        return Ok(());
    }
    let mut v = state.clone();
    if let Some(o) = v.as_object_mut() {
        o.insert("version".into(), 1.into());
        o.insert("game".into(), p.game.clone().into());
        o.insert("updated_ms".into(), now_ms.into());
    }
    write_atomic(&dir.join(STATE_FILE), &(v.to_string() + "\n"))
}

/// Takes the tickets the mod claimed. The claims file is moved aside first, so a line the mod
/// appends meanwhile lands in a new file and is read next time.
pub fn take_claims(p: &Pack) -> Vec<String> {
    let path = p.dir().join(CLAIMS_FILE);
    let taking = path.with_extension("taking");
    // A file left by an interrupted take is read again; claiming twice is harmless.
    let mut text = fs::read_to_string(&taking).unwrap_or_default();
    let _ = fs::remove_file(&taking);
    if fs::rename(&path, &taking).is_ok() {
        text.push('\n');
        text.push_str(&fs::read_to_string(&taking).unwrap_or_default());
    }
    let _ = fs::remove_file(&taking);
    let mut out: Vec<String> = Vec::new();
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if !out.iter().any(|o| o == l) {
            out.push(l.to_string());
        }
    }
    out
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

/// Starter bridge packs, built in from `core/packs/bridge/<name>.json`. The matching mods are in
/// `games/mods/<name>/`.
const BUILT_IN: [(&str, &str); 3] = [
    ("luanti", include_str!("../packs/bridge/luanti.json")),
    ("balatro", include_str!("../packs/bridge/balatro.json")),
    ("minecraft", include_str!("../packs/bridge/minecraft.json")),
];

/// `minecraft` is served by the Vowkeeper mod (TripleStandart/Vowkeeper, `KweztLink.java`), not by a mod in
/// `games/mods/`.
pub const STARTERS: [&str; 3] = ["luanti", "balatro", "minecraft"];

pub fn starter(name: &str) -> Option<Pack> {
    let name = name.to_lowercase();
    BUILT_IN.iter().find(|(n, _)| *n == name).and_then(|(_, t)| serde_json::from_str(t).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kwezt-bridge-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn starters_load_and_need_a_folder() {
        for (n, _) in BUILT_IN {
            assert!(STARTERS.contains(&n));
            let mut p = starter(n).unwrap();
            assert!(p.validate().is_err(), "a starter has no folder until it is added");
            p.folder = "/tmp".into();
            p.validate().unwrap();
            assert!(shop_entries(std::slice::from_ref(&p))[0]["id"].as_str().unwrap().starts_with("boon:"));
        }
    }

    #[test]
    fn boons_go_out_and_claims_come_back() {
        let d = tmp("flow");
        let mut p = starter("luanti").unwrap();
        p.folder = d.to_string_lossy().into();
        let t = vec![Ticket { ticket: "buy1".into(), boon: "diamonds".into(), name: "5 diamonds".into() }];
        assert!(write_boons(&p, &t).unwrap());
        assert!(!write_boons(&p, &t).unwrap(), "unchanged file is not rewritten");
        let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(d.join(BOONS_FILE)).unwrap()).unwrap();
        assert_eq!(v["boons"][0]["ticket"], "buy1");
        assert!(take_claims(&p).is_empty());
        fs::write(d.join(CLAIMS_FILE), "buy1\nbuy1\n\nbuy2\n").unwrap();
        assert_eq!(take_claims(&p), vec!["buy1".to_string(), "buy2".to_string()]);
        assert!(take_claims(&p).is_empty(), "claims are taken once");
        assert!(!d.join(CLAIMS_FILE).exists());
        write_state(&p, &serde_json::json!({"favor": 12, "debt": 0}), 5).unwrap();
        let s: serde_json::Value = serde_json::from_str(&fs::read_to_string(d.join(STATE_FILE)).unwrap()).unwrap();
        assert_eq!((s["favor"].as_i64(), s["updated_ms"].as_i64(), s["version"].as_i64()), (Some(12), Some(5), Some(1)));
        fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn bad_ids_and_missing_folders_are_refused() {
        let mut p = starter("balatro").unwrap();
        p.folder = "/no/such/kwezt/dir".into();
        assert!(write_boons(&p, &[]).is_err());
        p.boons[0].id = "a b".into();
        assert!(p.validate().is_err());
    }
}
