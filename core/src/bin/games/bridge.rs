//! `kwezt-games bridge`: boons for games with a small Kwezt mod inside (see `kwezt_core::bridge`
//! and the mods in games/mods/). The helper hands bought boons to the mod through a file and
//! claims what the mod gave (ShopBoons::apply_bridge in games/shop.rs).

use super::Ctx;
use kwezt_core::bridge::{self, Pack};
use std::path::PathBuf;

pub fn dir(ctx: &Ctx) -> PathBuf {
    ctx.dir.join("bridges")
}

pub fn packs(ctx: &Ctx) -> Vec<Pack> {
    bridge::load_dir(&dir(ctx)).packs
}

/// Where a game's mod keeps its files when the player does not say (Balatro's save folder).
fn default_folder(name: &str) -> Option<String> {
    let home = dirs::home_dir()?;
    let candidates: Vec<PathBuf> = match name {
        "balatro" => vec![
            dirs::config_dir().map(|d| d.join("Balatro")).unwrap_or_default(),
            home.join(".local/share/Steam/steamapps/compatdata/2379780/pfx/drive_c/users/steamuser/AppData/Roaming/Balatro"),
            home.join(".steam/steam/steamapps/compatdata/2379780/pfx/drive_c/users/steamuser/AppData/Roaming/Balatro"),
            home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/compatdata/2379780/pfx/drive_c/users/steamuser/AppData/Roaming/Balatro"),
        ],
        // Vowkeeper makes <game folder>/kwezt the first time Minecraft starts with it.
        "minecraft" => vec![
            home.join(".minecraft/kwezt"),
            home.join(".var/app/com.mojang.Minecraft/.minecraft/kwezt"),
            dirs::config_dir().map(|d| d.join(".minecraft/kwezt")).unwrap_or_default(), // Windows: %APPDATA%\.minecraft
        ],
        _ => vec![],
    };
    candidates.into_iter().find(|p| p.is_dir()).map(|p| p.to_string_lossy().to_string())
}

pub fn cmd_bridge(ctx: &Ctx, args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str).unwrap_or("list") {
        "list" => {
            let l = bridge::load_dir(&dir(ctx));
            for p in &l.problems {
                eprintln!("Skipped bridge {p}");
            }
            if l.packs.is_empty() {
                println!("No mod bridges yet. Add one with: kwezt-games bridge add luanti <world folder>");
            }
            for p in &l.packs {
                println!("{} ({} boons) via {}:", p.game, p.boons.len(), p.dir().display());
                for b in &p.boons {
                    println!("  {:<12} {:>5} Favor  {}", b.id, b.cost, b.name);
                }
            }
            println!("Starter bridges: {}", bridge::STARTERS.join(", "));
            Ok(())
        }
        "add" => {
            let name = args.get(1).ok_or_else(|| format!("name a starter bridge: {}", bridge::STARTERS.join(", ")))?.to_lowercase();
            let mut pack = bridge::starter(&name).ok_or_else(|| format!("no starter bridge called {name}. There are: {}", bridge::STARTERS.join(", ")))?;
            pack.folder = match args.get(2) {
                Some(f) => f.clone(),
                None => default_folder(&name).ok_or_else(|| format!("say which folder the {} mod uses, e.g. kwezt-games bridge add {name} <folder>", pack.game))?,
            };
            pack.validate()?;
            if !pack.dir().is_dir() {
                return Err(format!("the folder {} does not exist", pack.dir().display()));
            }
            std::fs::create_dir_all(dir(ctx)).map_err(|e| e.to_string())?;
            let path = dir(ctx).join(format!("{name}.json"));
            std::fs::write(&path, serde_json::to_string_pretty(&pack).unwrap() + "\n").map_err(|e| e.to_string())?;
            bridge::write_boons(&pack, &[]).map_err(|e| e.to_string())?;
            println!("Added {} ({} boons): {}", pack.game, pack.boons.len(), path.display());
            println!("  Boons go to: {}", pack.dir().display());
            if !pack.note.is_empty() {
                println!("  Note: {}", pack.note);
            }
            if name == "minecraft" {
                println!("The Minecraft side is the Vowkeeper mod, 1.12.0 or newer (see KWEZT.md in its repository). Boons show up in the Shop while Kwezt runs (kwezt-games start).");
            } else {
                println!("Install the mod from games/mods/{name}/ (see its README). Boons show up in the Shop while Kwezt runs (kwezt-games start).");
            }
            Ok(())
        }
        "check" => {
            for p in packs(ctx) {
                let d = p.dir();
                let state = if !d.is_dir() {
                    "folder missing".to_string()
                } else if d.join(bridge::BOONS_FILE).exists() {
                    "ready".to_string()
                } else {
                    "no boons file yet (starts with kwezt-games start)".to_string()
                };
                println!("{}: {state} ({})", p.game, d.display());
            }
            Ok(())
        }
        "folder" | "where" => {
            println!("{}", dir(ctx).display());
            Ok(())
        }
        other => Err(format!("unknown bridge command \"{other}\". Use list, add <name> [folder], check or folder")),
    }
}
