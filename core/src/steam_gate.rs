//! Puts the Kwezt launcher gate in front of Steam games by editing their Launch Options
//! (`userdata/<user>/config/localconfig.vdf`, key `Software/Valve/Steam/apps/<appid>/LaunchOptions`),
//! so the person does not have to paste `kwezt-games gate -- %command%` into every game.
//!
//! Steam rewrites that file when it exits, so it must be closed while Kwezt edits it. A copy of
//! the original is kept next to it (`localconfig.vdf.kwezt-backup`). Launch options the person
//! already had (`PROTON_LOG=1 %command% -novid`) are kept: the gate goes right before `%command%`.

use crate::vdf::{self, Value};
use std::path::{Path, PathBuf};

/// Steam's own tools, not games: never gated.
const NOT_GAMES: [&str; 5] = ["Proton", "Steam Linux Runtime", "Steamworks Common Redistributables", "SteamVR", "Steam Controller"];

#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    pub appid: String,
    pub name: String,
    /// Folder of the game: `<library>/steamapps/common/<installdir>`.
    pub dir: PathBuf,
}

/// The text the gate puts before `%command%`.
pub fn prefix(exe: &Path) -> String {
    format!("\"{}\" gate -- ", exe.display())
}

/// Where a Kwezt gate starts in a launch option (any kwezt-games path, so a moved program is
/// still recognised), and where it ends.
fn find_gate(opts: &str) -> Option<(usize, usize)> {
    let marker = " gate -- ";
    let at = opts.find(marker)?;
    let before = &opts[..at];
    if !(before.ends_with("kwezt-games\"") || before.ends_with("kwezt-games.exe\"")) {
        return None;
    }
    let start = before[..before.len() - 1].rfind('"')?;
    Some((start, at + marker.len()))
}

pub fn is_gated(opts: &str) -> bool {
    find_gate(opts).is_some()
}

/// The launch option with the gate added (unchanged when it already has one).
pub fn wrap(opts: &str, exe: &Path) -> String {
    if is_gated(opts) {
        return opts.to_string();
    }
    let p = prefix(exe);
    let opts = opts.trim();
    if opts.is_empty() {
        format!("{p}%command%")
    } else if let Some(i) = opts.find("%command%") {
        format!("{}{p}{}", &opts[..i], &opts[i..])
    } else {
        // Plain arguments: Steam adds them after the game, so they go after %command%.
        format!("{p}%command% {opts}")
    }
}

/// The launch option with the gate removed. `None` means "no launch option at all".
pub fn unwrap(opts: &str) -> Option<String> {
    let rest = match find_gate(opts) {
        Some((s, e)) => format!("{}{}", &opts[..s], &opts[e..]),
        None => opts.to_string(),
    };
    let rest = rest.trim();
    // "%command% -novid" means the same as "-novid" to Steam: give back the plain form.
    let rest = rest.strip_prefix("%command% ").unwrap_or(rest).trim();
    (!rest.is_empty() && rest != "%command%").then(|| rest.to_string())
}

/// Steam folders on this computer (`KWEZT_STEAM_DIR` overrides, for tests).
pub fn steam_roots() -> Vec<PathBuf> {
    if let Some(d) = std::env::var_os("KWEZT_STEAM_DIR") {
        return vec![PathBuf::from(d)];
    }
    let mut c = Vec::new();
    if let Some(h) = dirs::home_dir() {
        c.push(h.join(".local/share/Steam"));
        c.push(h.join(".steam/steam"));
        c.push(h.join(".steam/debian-installation"));
    }
    if cfg!(windows) {
        for v in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Some(p) = std::env::var_os(v) {
                c.push(PathBuf::from(p).join("Steam"));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    c.into_iter().filter(|p| p.join("userdata").is_dir()).filter(|p| seen.insert(std::fs::canonicalize(p).unwrap_or(p.clone()))).collect()
}

/// The Flatpak Steam folder, if it exists: the gate cannot run from inside its sandbox.
pub fn flatpak_steam() -> Option<PathBuf> {
    let p = dirs::home_dir()?.join(".var/app/com.valvesoftware.Steam/.local/share/Steam");
    p.join("userdata").is_dir().then_some(p)
}

/// Installed games in every Steam library of `root`, sorted by name.
pub fn installed_games(root: &Path) -> Vec<Game> {
    let mut libs = vec![root.join("steamapps")];
    if let Ok(t) = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
        if let Ok(v) = vdf::parse(&t) {
            if let Some(lf) = v.get("libraryfolders") {
                for (_, lib) in lf.entries() {
                    if let Some(p) = lib.get("path").and_then(Value::str) {
                        let s = Path::new(p).join("steamapps");
                        if !libs.contains(&s) {
                            libs.push(s);
                        }
                    }
                }
            }
        }
    }
    let mut games = Vec::new();
    for lib in libs {
        let Ok(rd) = std::fs::read_dir(&lib) else { continue };
        for e in rd.flatten() {
            let f = e.file_name().to_string_lossy().to_string();
            if !(f.starts_with("appmanifest_") && f.ends_with(".acf")) {
                continue;
            }
            let Ok(v) = std::fs::read_to_string(e.path()).map_err(|e| e.to_string()).and_then(|t| vdf::parse(&t)) else { continue };
            let Some(st) = v.get("AppState") else { continue };
            let (Some(id), Some(name)) = (st.get("appid").and_then(Value::str), st.get("name").and_then(Value::str)) else { continue };
            if NOT_GAMES.iter().any(|n| name.starts_with(n)) || games.iter().any(|g: &Game| g.appid == id) {
                continue;
            }
            let dir = lib.join("common").join(st.get("installdir").and_then(Value::str).unwrap_or(name));
            games.push(Game { appid: id.to_string(), name: name.to_string(), dir });
        }
    }
    games.sort_by_key(|g| g.name.to_lowercase());
    games
}

/// Every Steam user's localconfig.vdf under `root`.
pub fn localconfigs(root: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(root.join("userdata")) else { return Vec::new() };
    let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path().join("config/localconfig.vdf")).filter(|p| p.is_file()).collect();
    v.sort();
    v
}

fn apps_mut(root: &mut Value) -> Option<&mut Value> {
    root.obj_mut("UserLocalConfigStore")?.obj_mut("Software")?.obj_mut("Valve")?.obj_mut("Steam")?.obj_mut("apps")
}

/// Launch options per app id in one localconfig.vdf.
pub fn launch_options(config: &Path) -> Result<Vec<(String, String)>, String> {
    let mut v = vdf::parse(&std::fs::read_to_string(config).map_err(|e| e.to_string())?)?;
    let apps = apps_mut(&mut v).ok_or("unexpected localconfig.vdf layout")?;
    Ok(apps.entries().iter().filter_map(|(id, a)| Some((id.clone(), a.get("LaunchOptions")?.str()?.to_string()))).collect())
}

/// Adds (`on`) or removes the gate for `games` in one localconfig.vdf. Returns how many changed.
pub fn apply(config: &Path, games: &[Game], exe: &Path, on: bool) -> Result<usize, String> {
    let text = std::fs::read_to_string(config).map_err(|e| format!("{}: {e}", config.display()))?;
    let mut v = vdf::parse(&text).map_err(|e| format!("{}: {e}", config.display()))?;
    let apps = apps_mut(&mut v).ok_or("unexpected localconfig.vdf layout")?;
    let mut changed = 0;
    for g in games {
        let Some(app) = apps.obj_mut(&g.appid) else { continue };
        let old = app.get("LaunchOptions").and_then(Value::str).unwrap_or("").to_string();
        let new = if on { Some(wrap(&old, exe)) } else { unwrap(&old) };
        if new.as_deref().unwrap_or("") != old {
            app.set_str("LaunchOptions", new.as_deref());
            changed += 1;
        }
    }
    if changed > 0 {
        let backup = config.with_extension("vdf.kwezt-backup");
        if !backup.exists() {
            std::fs::write(&backup, &text).map_err(|e| e.to_string())?;
        }
        let tmp = config.with_extension("vdf.kwezt-tmp");
        std::fs::write(&tmp, vdf::to_string(&v)).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, config).map_err(|e| e.to_string())?;
    }
    Ok(changed)
}

/// True while the Steam client runs (it would overwrite the edit when it exits).
pub fn steam_running() -> bool {
    if std::env::var_os("KWEZT_STEAM_DIR").is_some() {
        return false;
    }
    if cfg!(windows) {
        return std::process::Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq steam.exe", "/NH"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains("steam.exe"))
            .unwrap_or(false);
    }
    std::fs::read_dir("/proc").into_iter().flatten().flatten().any(|e| {
        std::fs::read_to_string(e.path().join("comm")).map(|c| matches!(c.trim(), "steam" | "steamwebhelper")).unwrap_or(false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_and_unwrap() {
        let exe = Path::new("/home/me/.local/bin/kwezt-games");
        let g = "\"/home/me/.local/bin/kwezt-games\" gate -- %command%";
        assert_eq!(wrap("", exe), g);
        assert_eq!(wrap(g, exe), g, "never twice");
        assert_eq!(wrap("PROTON_LOG=1 %command% -novid", exe), "PROTON_LOG=1 \"/home/me/.local/bin/kwezt-games\" gate -- %command% -novid");
        assert_eq!(wrap("-novid", exe), "\"/home/me/.local/bin/kwezt-games\" gate -- %command% -novid");
        assert_eq!(unwrap(g), None);
        assert_eq!(unwrap("PROTON_LOG=1 \"/old/place/kwezt-games\" gate -- %command% -novid").as_deref(), Some("PROTON_LOG=1 %command% -novid"));
        assert_eq!(unwrap("-novid").as_deref(), Some("-novid"));
        assert!(is_gated("\"C:\\Kwezt\\kwezt-games.exe\" gate -- %command%"));
        assert!(!is_gated("\"/usr/bin/other\" gate -- %command%"));
    }

    #[test]
    fn edits_a_steam_folder() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        std::fs::create_dir_all(root.join("steamapps")).unwrap();
        std::fs::create_dir_all(root.join("userdata/123/config")).unwrap();
        std::fs::write(root.join("steamapps/appmanifest_620.acf"), "\"AppState\"\n{\n\t\"appid\"\t\t\"620\"\n\t\"name\"\t\t\"Portal 2\"\n}\n").unwrap();
        std::fs::write(root.join("steamapps/appmanifest_1493710.acf"), "\"AppState\"\n{\n\t\"appid\"\t\t\"1493710\"\n\t\"name\"\t\t\"Proton Experimental\"\n}\n").unwrap();
        std::fs::write(root.join("steamapps/appmanifest_70.acf"), "\"AppState\"\n{\n\t\"appid\"\t\t\"70\"\n\t\"name\"\t\t\"Half-Life\"\n}\n").unwrap();
        let cfg = root.join("userdata/123/config/localconfig.vdf");
        std::fs::write(&cfg, "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"70\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"-novid\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n").unwrap();

        let games = installed_games(root);
        assert_eq!(games.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Half-Life", "Portal 2"], "Proton is not a game");
        assert_eq!(localconfigs(root), vec![cfg.clone()]);
        let exe = Path::new("/k/kwezt-games");
        assert_eq!(apply(&cfg, &games, exe, true).unwrap(), 2);
        assert_eq!(apply(&cfg, &games, exe, true).unwrap(), 0, "second run changes nothing");
        let opts = launch_options(&cfg).unwrap();
        assert!(opts.contains(&("70".into(), "\"/k/kwezt-games\" gate -- %command% -novid".into())));
        assert!(opts.contains(&("620".into(), "\"/k/kwezt-games\" gate -- %command%".into())));
        assert!(cfg.with_extension("vdf.kwezt-backup").is_file());
        assert_eq!(apply(&cfg, &games, exe, false).unwrap(), 2);
        assert_eq!(launch_options(&cfg).unwrap(), vec![("70".to_string(), "-novid".to_string())]);
    }
}
