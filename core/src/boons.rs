//! Boon packs: rewards bought with Favor that change a running emulated game, written as
//! plain JSON files so no code is needed per game.
//!
//! ```json
//! {
//!   "game": "Super Mario Land",
//!   "match": { "name_contains": ["Super Mario Land"], "crc32": ["90776841"] },
//!   "boons": [
//!     { "id": "lives", "name": "Full lives", "cost": 40,
//!       "write": [ { "address": "DA15", "bytes": "09" } ] },
//!     { "id": "star", "name": "Invincible for 60 s", "cost": 80, "hold_secs": 60,
//!       "write": [ { "address": "D07A", "bytes": "01" } ] }
//!   ]
//! }
//! ```
//!
//! Addresses are the emulator's memory addresses as RetroArch's `WRITE_CORE_MEMORY` sees them
//! (hex). `hold_secs` keeps writing the value for that long (e.g. invincibility); without it the
//! values are written once. Boons are rewards only, so a pack can never take anything away.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Match {
    /// Case-insensitive parts of the game's file name; any one is enough.
    #[serde(default)]
    pub name_contains: Vec<String>,
    /// CRC32 values of the game file (hex, as RetroArch reports them); any one is enough.
    #[serde(default)]
    pub crc32: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Write {
    pub address: String,
    pub bytes: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Boon {
    pub id: String,
    pub name: String,
    pub cost: i64,
    #[serde(default)]
    pub hold_secs: u32,
    pub write: Vec<Write>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pack {
    pub game: String,
    #[serde(rename = "match")]
    pub matcher: Match,
    pub boons: Vec<Boon>,
}

/// A memory write ready to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Poke {
    pub address: u32,
    pub bytes: Vec<u8>,
}

pub fn parse_hex_bytes(s: &str) -> Result<Vec<u8>, String> {
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.is_empty() || !clean.len().is_multiple_of(2) {
        return Err(format!("\"{s}\" must be pairs of hex digits, e.g. \"09\" or \"63 00\""));
    }
    (0..clean.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&clean[i..i + 2], 16).map_err(|_| format!("\"{s}\" is not hex")))
        .collect()
}

impl Boon {
    pub fn pokes(&self) -> Result<Vec<Poke>, String> {
        if self.write.is_empty() {
            return Err(format!("boon {} has no writes", self.id));
        }
        self.write
            .iter()
            .map(|w| {
                let a = w.address.trim().trim_start_matches("0x").trim_start_matches("0X");
                let address = u32::from_str_radix(a, 16).map_err(|_| format!("boon {}: address \"{}\" is not hex", self.id, w.address))?;
                Ok(Poke { address, bytes: parse_hex_bytes(&w.bytes)? })
            })
            .collect()
    }
}

impl Pack {
    pub fn matches(&self, game: &str, crc32: Option<&str>) -> bool {
        let g = game.to_lowercase();
        let by_name = self.matcher.name_contains.iter().any(|n| !n.trim().is_empty() && g.contains(&n.to_lowercase()));
        let by_crc = crc32
            .map(|c| self.matcher.crc32.iter().any(|m| m.trim().trim_start_matches("0x").eq_ignore_ascii_case(c.trim_start_matches("0x"))))
            .unwrap_or(false);
        by_name || by_crc
    }

    /// Checks every boon so mistakes show when the pack is loaded, not mid-game.
    pub fn validate(&self) -> Result<(), String> {
        for b in &self.boons {
            if b.cost <= 0 {
                return Err(format!("boon {} needs a cost above 0", b.id));
            }
            b.pokes()?;
        }
        Ok(())
    }
}

pub struct Loaded {
    pub packs: Vec<Pack>,
    /// Files that could not be read, with the reason.
    pub problems: Vec<String>,
}

/// Loads every `*.json` pack in a folder. A broken file is reported, never fatal.
pub fn load_dir(dir: &Path) -> io::Result<Loaded> {
    let mut out = Loaded { packs: Vec::new(), problems: Vec::new() };
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(e),
    };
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
    Ok(out)
}

/// A file- and id-friendly version of a name: lower case, letters and digits, dashes between.
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for ch in s.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let t = out.trim_matches('-').to_string();
    if t.is_empty() { "game".into() } else { t }
}

/// The shop item id of a boon: `boon:<game slug>:<boon id>`.
pub fn shop_id(pack: &Pack, boon: &Boon) -> String {
    format!("boon:{}:{}", slug(&pack.game), boon.id)
}

/// Every boon as a shop item (kind `game`), for the synced `game_boons` setting. The app's shop
/// lists these, so a boon can be bought on any device (also the phone); the desktop helper
/// applies it the next time that game runs.
pub fn shop_entries(packs: &[Pack]) -> Vec<serde_json::Value> {
    packs
        .iter()
        .flat_map(|p| {
            p.boons.iter().map(move |b| {
                let hold = if b.hold_secs > 0 { format!(" Lasts {} s.", b.hold_secs) } else { String::new() };
                serde_json::json!({
                    "id": shop_id(p, b),
                    "name": format!("{} ({})", b.name, p.game),
                    "kind": "game",
                    "cost": b.cost,
                    "minutes": 0,
                    "note": format!("Happens in {} the next time it runs in RetroArch while Kwezt runs in the background on your computer.{hold}", p.game),
                })
            })
        })
        .collect()
}

/// The pack and boon behind a shop item id.
pub fn by_shop_id<'a>(packs: &'a [Pack], id: &str) -> Option<(&'a Pack, &'a Boon)> {
    packs.iter().find_map(|p| p.boons.iter().find(|b| shop_id(p, b) == id).map(|b| (p, b)))
}

/// The pack for the running game, if any.
pub fn for_game<'a>(packs: &'a [Pack], game: &str, crc32: Option<&str>) -> Option<&'a Pack> {
    packs.iter().find(|p| p.matches(game, crc32))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACK: &str = r#"{
      "game": "Test", "match": { "name_contains": ["kwezttest"], "crc32": ["188EA833"] },
      "boons": [ { "id": "lives", "name": "Lives", "cost": 30,
                   "write": [ { "address": "0xC010", "bytes": "63 01" } ] } ] }"#;

    #[test]
    fn shop_items_for_boons() {
        let p: Pack = serde_json::from_str(PACK).unwrap();
        let e = shop_entries(std::slice::from_ref(&p));
        assert_eq!(e[0]["id"], "boon:test:lives");
        assert_eq!(e[0]["kind"], "game");
        assert_eq!(e[0]["cost"], 30);
        let packs = vec![p];
        assert_eq!(by_shop_id(&packs, "boon:test:lives").map(|(_, b)| b.id.as_str()), Some("lives"));
        assert_eq!(slug("Super Mario Land (World)"), "super-mario-land-world");
    }

    #[test]
    fn parses_and_matches() {
        let p: Pack = serde_json::from_str(PACK).unwrap();
        p.validate().unwrap();
        assert!(p.matches("KweztTest (World)", None));
        assert!(p.matches("other", Some("188ea833")));
        assert!(!p.matches("other", Some("00000000")));
        assert_eq!(p.boons[0].pokes().unwrap(), vec![Poke { address: 0xc010, bytes: vec![0x63, 0x01] }]);
    }

    #[test]
    fn bad_values_are_reported() {
        assert!(parse_hex_bytes("6").is_err());
        assert!(parse_hex_bytes("zz").is_err());
        let mut p: Pack = serde_json::from_str(PACK).unwrap();
        p.boons[0].cost = 0;
        assert!(p.validate().is_err());
    }

    #[test]
    fn loads_folder_and_skips_broken_files() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a.json"), PACK).unwrap();
        fs::write(d.path().join("b.json"), "{ nope").unwrap();
        let l = load_dir(d.path()).unwrap();
        assert_eq!((l.packs.len(), l.problems.len()), (1, 1));
        assert!(load_dir(&d.path().join("missing")).unwrap().packs.is_empty());
    }
}
