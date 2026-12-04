//! Log watchers: many PC games write what happens to a text log (Minecraft's `latest.log`,
//! Unity's `Player.log`, ...). A watcher pack names the log and plain-text patterns; when a new
//! line matches, Kwezt reacts with a banner or a well-timed nudge. Reading a log never touches
//! the game, and nothing here pays Favor (Favor only comes from tasks and habits).
//!
//! ```json
//! {
//!   "game": "Minecraft",
//!   "log": "~/.minecraft/logs/latest.log",
//!   "rules": [
//!     { "when": "[CHAT] {player} has made the advancement [{what}]", "do": "banner",
//!       "text": "Advancement: {what}! Next quest: {next}" },
//!     { "when": "Saving and pausing game", "do": "stop_point" },
//!     { "when": "[CHAT] * was slain by *", "do": "count", "every": 5,
//!       "text": "{count} defeats. Breather? Quick quest: {next}" }
//!   ]
//! }
//! ```
//!
//! Patterns are plain text matched anywhere in a line: `*` stands for anything, `{name}` for
//! anything that is kept and can be used in the text. No regular expressions needed.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Show `text` as a banner.
    #[default]
    Banner,
    /// A safe moment to stop (the game paused or saved): tell the player if games are locked,
    /// playtime ran out or a quest is overdue; otherwise suggest the next quest now and then.
    StopPoint,
    /// Count matches; every `every` of them, show `text` (with `{count}`).
    Count,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub when: String,
    #[serde(rename = "do", default)]
    pub action: Action,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub every: u32,
    /// At most one reaction per this many seconds (default 20).
    #[serde(default)]
    pub cooldown_secs: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pack {
    pub game: String,
    /// The log file; `~` is your home folder. Several can be given; the first that exists is used.
    #[serde(default)]
    pub log: String,
    #[serde(default)]
    pub logs: Vec<String>,
    pub rules: Vec<Rule>,
}

impl Pack {
    pub fn log_paths(&self) -> Vec<PathBuf> {
        let mut v: Vec<&String> = Vec::new();
        if !self.log.is_empty() {
            v.push(&self.log);
        }
        v.extend(self.logs.iter());
        v.into_iter().map(|p| expand_home(p)).collect()
    }

    pub fn log_path(&self) -> Option<PathBuf> {
        let paths = self.log_paths();
        paths.iter().find(|p| p.exists()).cloned().or_else(|| paths.into_iter().next())
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.log_paths().is_empty() {
            return Err(format!("{}: give the log file in \"log\"", self.game));
        }
        for r in &self.rules {
            if r.when.trim().is_empty() || r.when.trim() == "*" {
                return Err(format!("{}: a rule needs a \"when\" pattern", self.game));
            }
            if r.action == Action::Count && r.every == 0 {
                return Err(format!("{}: a count rule needs \"every\" (for example 5)", self.game));
            }
            if r.action != Action::StopPoint && r.text.trim().is_empty() {
                return Err(format!("{}: the rule for \"{}\" needs a \"text\"", self.game, r.when));
            }
        }
        Ok(())
    }
}

pub fn expand_home(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) {
        if let Some(h) = dirs::home_dir() {
            return h.join(rest);
        }
    }
    if let Some(rest) = p.strip_prefix("%APPDATA%") {
        if let Some(d) = dirs::config_dir() {
            return d.join(rest.trim_start_matches(['/', '\\']));
        }
    }
    PathBuf::from(p)
}

#[derive(Debug, Clone, PartialEq)]
enum Part {
    Text(String),
    Any,
    Keep(String),
}

fn parts(pattern: &str) -> Vec<Part> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' => {
                if !text.is_empty() {
                    out.push(Part::Text(std::mem::take(&mut text)));
                }
                out.push(Part::Any);
            }
            '{' => {
                let mut name = String::new();
                let mut closed = false;
                for n in chars.by_ref() {
                    if n == '}' {
                        closed = true;
                        break;
                    }
                    name.push(n);
                }
                if closed && !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    if !text.is_empty() {
                        out.push(Part::Text(std::mem::take(&mut text)));
                    }
                    out.push(Part::Keep(name));
                } else {
                    text.push('{');
                    text.push_str(&name);
                    if closed {
                        text.push('}');
                    }
                }
            }
            _ => text.push(c),
        }
    }
    if !text.is_empty() {
        out.push(Part::Text(text));
    }
    out
}

fn match_at(line: &str, parts: &[Part], kept: &mut Vec<(String, String)>) -> bool {
    match parts.first() {
        None => true,
        Some(Part::Text(t)) => line.starts_with(t.as_str()) && match_at(&line[t.len()..], &parts[1..], kept),
        Some(Part::Any) | Some(Part::Keep(_)) => {
            // Shortest first, so "{player} has" keeps just the name. A wildcard at the very end
            // takes the rest of the line.
            let ends: Vec<usize> = if parts.len() == 1 { vec![line.len()] } else { line.char_indices().map(|(i, _)| i).chain([line.len()]).collect() };
            for end in ends {
                let n = kept.len();
                if let Some(Part::Keep(name)) = parts.first() {
                    kept.push((name.clone(), line[..end].to_string()));
                }
                if match_at(&line[end..], &parts[1..], kept) {
                    return true;
                }
                kept.truncate(n);
            }
            false
        }
    }
}

/// Matches a pattern anywhere in a line. Returns the kept `{name}` parts, or None.
pub fn matches(pattern: &str, line: &str) -> Option<HashMap<String, String>> {
    let p = parts(pattern);
    // Quick no: every plain-text part must be somewhere in the line.
    if p.iter().any(|x| matches!(x, Part::Text(t) if !line.contains(t.as_str()))) {
        return None;
    }
    for (start, _) in line.char_indices().chain([(line.len(), ' ')]) {
        let mut kept = Vec::new();
        if match_at(&line[start..], &p, &mut kept) {
            return Some(kept.into_iter().map(|(k, v)| (k, v.trim().to_string())).collect());
        }
    }
    None
}

/// Fills `{name}` in a text from the given values; unknown names stay as they are.
pub fn fill(text: &str, values: &HashMap<String, String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        match rest[i..].find('}') {
            Some(j) => {
                let name = &rest[i + 1..i + j];
                match values.get(name) {
                    Some(v) => out.push_str(v),
                    None => out.push_str(&rest[i..=i + j]),
                }
                rest = &rest[i + j + 1..];
            }
            None => {
                out.push_str(&rest[i..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Follows a growing log file: returns only lines written since the last call. A new file
/// (smaller than before, as when a game starts a fresh `latest.log`) is read from the start.
#[derive(Debug, Default)]
pub struct Tail {
    pos: Option<u64>,
    partial: String,
}

impl Tail {
    /// New lines since the last call. The first call only finds the end (old lines are history).
    pub fn new_lines(&mut self, path: &Path) -> io::Result<Vec<String>> {
        let mut f = match fs::File::open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if self.pos.is_some() {
                    self.pos = Some(0); // the game removed it; read the next one from the start
                }
                return Ok(Vec::new());
            }
            Err(e) => return Err(e),
        };
        let len = f.metadata()?.len();
        let Some(pos) = self.pos else {
            self.pos = Some(len);
            return Ok(Vec::new());
        };
        let pos = if len < pos {
            self.partial.clear();
            0
        } else {
            pos
        };
        if len == pos {
            self.pos = Some(pos);
            return Ok(Vec::new());
        }
        // At most 1 MB per look, so a huge log cannot stall the helper.
        let take = (len - pos).min(1 << 20);
        f.seek(SeekFrom::Start(pos))?;
        let mut buf = vec![0; take as usize];
        f.read_exact(&mut buf)?;
        self.pos = Some(pos + take);
        self.partial.push_str(&String::from_utf8_lossy(&buf));
        let mut lines: Vec<String> = self.partial.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
        self.partial = lines.pop().unwrap_or_default();
        Ok(lines)
    }
}

pub struct Loaded {
    pub packs: Vec<Pack>,
    pub problems: Vec<String>,
}

/// Loads every `*.json` watcher pack in a folder; a broken file is reported, never fatal.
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

/// Starter packs Kwezt can install (`kwezt-games logs add minecraft`).
pub fn starter(name: &str) -> Option<Pack> {
    let text = match name.to_lowercase().as_str() {
        "minecraft" => MINECRAFT,
        _ => return None,
    };
    serde_json::from_str(text).ok()
}

pub const STARTERS: [&str; 1] = ["minecraft"];

/// Minecraft Java Edition. The client log has chat lines like
/// `[Render thread/INFO]: [System] [CHAT] Alex has made the advancement [Stone Age]`, and
/// "Saving and pausing game..." when the pause menu opens in single player.
const MINECRAFT: &str = r#"{
  "game": "Minecraft",
  "log": "~/.minecraft/logs/latest.log",
  "logs": ["%APPDATA%/.minecraft/logs/latest.log", "~/.var/app/com.mojang.Minecraft/.minecraft/logs/latest.log"],
  "rules": [
    { "when": "[CHAT] {player} has made the advancement [{what}]", "do": "banner",
      "text": "Advancement: {what}!  Next quest: {next}" },
    { "when": "[CHAT] {player} has completed the challenge [{what}]", "do": "banner",
      "text": "Challenge done: {what}!  Next quest: {next}" },
    { "when": "Saving and pausing game", "do": "stop_point" },
    { "when": "Stopping singleplayer server", "do": "stop_point" },
    { "when": "[CHAT] * was slain by *", "do": "count", "every": 5,
      "text": "{count} defeats. Time for a breather? Quick quest: {next}" }
  ]
}"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_patterns_match_and_keep_parts() {
        let line = "[12:01:02] [Render thread/INFO]: [System] [CHAT] Alex has made the advancement [Stone Age]";
        let m = matches("[CHAT] {player} has made the advancement [{what}]", line).unwrap();
        assert_eq!(m["player"], "Alex");
        assert_eq!(m["what"], "Stone Age");
        assert!(matches("[CHAT] * was slain by *", "[CHAT] Alex was slain by Zombie").is_some());
        assert!(matches("[CHAT] * was slain by *", "[CHAT] Alex fell from a high place").is_none());
        assert!(matches("Saving and pausing game", "[Server thread/INFO]: Saving and pausing game...").is_some());
        assert_eq!(matches("{a}", "x y").unwrap()["a"], "x y");
        // Braces that are not a name are plain text.
        assert!(matches("{not a name}", "a {not a name} b").is_some());
    }

    #[test]
    fn fills_text() {
        let mut v = HashMap::new();
        v.insert("what".to_string(), "Stone Age".to_string());
        assert_eq!(fill("Advancement: {what}! {unknown}", &v), "Advancement: Stone Age! {unknown}");
    }

    #[test]
    fn tail_reads_only_new_lines_and_follows_a_new_file() {
        let dir = std::env::temp_dir().join(format!("kwezt-tail-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("latest.log");
        fs::write(&p, "old line\n").unwrap();
        let mut t = Tail::default();
        assert!(t.new_lines(&p).unwrap().is_empty());
        let mut f = fs::OpenOptions::new().append(true).open(&p).unwrap();
        use std::io::Write;
        write!(f, "one\ntw").unwrap();
        assert_eq!(t.new_lines(&p).unwrap(), vec!["one"]);
        write!(f, "o\r\n").unwrap();
        assert_eq!(t.new_lines(&p).unwrap(), vec!["two"]);
        fs::write(&p, "fresh\n").unwrap();
        assert_eq!(t.new_lines(&p).unwrap(), vec!["fresh"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn starter_packs_are_valid() {
        for s in STARTERS {
            let p = starter(s).unwrap();
            p.validate().unwrap();
        }
        let bad: Pack = serde_json::from_str(r#"{"game":"x","log":"a.log","rules":[{"when":"*","text":"t"}]}"#).unwrap();
        assert!(bad.validate().is_err());
    }
}
