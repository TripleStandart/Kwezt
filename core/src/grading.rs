//! Grading rules: W = D x T x S, finishing pays round_half_up(10 W) Favor, missing costs
//! round_half_up(6 W) Debt (never for untagged items). Numbers come from
//! `fixtures/grading/tables.json`, compiled in as the defaults.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The default tables, the same file the fixtures use.
pub const DEFAULT_TABLES_JSON: &str = include_str!("../../fixtures/grading/tables.json");

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TimeBracket {
    pub max_minutes: Option<u32>,
    pub factor: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TimeTable {
    pub none: f64,
    pub brackets: Vec<TimeBracket>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StakesTable {
    pub none: f64,
    pub by_priority: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Tables {
    pub favor_per_w: f64,
    pub debt_per_w: f64,
    pub grades: Vec<String>,
    pub untagged_grade: String,
    pub difficulty: BTreeMap<String, f64>,
    pub time: TimeTable,
    pub stakes: StakesTable,
}

impl Default for Tables {
    fn default() -> Self {
        serde_json::from_str(DEFAULT_TABLES_JSON).expect("built-in grading tables are valid JSON")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Task,
    Habit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Done,
    Missed,
}

/// An item as a source (or the built-in list) describes it.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Item {
    #[serde(default = "default_kind")]
    pub kind: Kind,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub estimate_minutes: Option<u32>,
    #[serde(default)]
    pub priority: Option<u8>,
    /// Local in-app grade override. Beats everything; never written back to the source.
    #[serde(default)]
    pub r#override: Option<String>,
}

fn default_kind() -> Kind {
    Kind::Task
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GradeSource {
    Override,
    Tag,
    Bracket,
    Untagged,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grade {
    pub grade: String,
    pub grade_source: GradeSource,
    pub punishable: bool,
    #[serde(rename = "D")]
    pub d: f64,
    #[serde(rename = "T")]
    pub t: f64,
    #[serde(rename = "S")]
    pub s: f64,
    #[serde(rename = "W")]
    pub w: f64,
    pub favor: i64,
    pub debt: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GradeError {
    UnknownOverride(String),
    UnknownPriority(u8),
    NoOpenEndedBracket,
}

impl std::fmt::Display for GradeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GradeError::UnknownOverride(g) => write!(f, "unknown override grade {g:?}"),
            GradeError::UnknownPriority(p) => write!(f, "unknown priority {p}"),
            GradeError::NoOpenEndedBracket => write!(f, "time brackets must end with max_minutes: null"),
        }
    }
}

impl std::error::Error for GradeError {}

/// Order: override > grade tag (first one wins) > bracket word at the end of the title > untagged.
pub fn resolve_grade(item: &Item, tables: &Tables) -> Result<(String, GradeSource), GradeError> {
    let is_grade = |w: &str| tables.grades.iter().any(|g| g == w);
    if let Some(o) = item.r#override.as_deref().filter(|o| !o.is_empty()) {
        if !is_grade(o) {
            return Err(GradeError::UnknownOverride(o.to_string()));
        }
        return Ok((o.to_string(), GradeSource::Override));
    }
    for tag in &item.tags {
        let word = tag.trim_start_matches('#').trim().to_lowercase();
        if is_grade(&word) {
            return Ok((word, GradeSource::Tag));
        }
    }
    if let Some(word) = bracket_word(&item.title) {
        if is_grade(&word) {
            return Ok((word, GradeSource::Bracket));
        }
    }
    Ok((tables.untagged_grade.clone(), GradeSource::Untagged))
}

/// The lowercase word in a trailing `(word)`, letters only, trailing spaces allowed.
fn bracket_word(title: &str) -> Option<String> {
    let t = title.trim_end();
    let inner = t.strip_suffix(')')?;
    let open = inner.rfind('(')?;
    let word = &inner[open + 1..];
    if !word.is_empty() && word.chars().all(|c| c.is_ascii_alphabetic()) {
        Some(word.to_lowercase())
    } else {
        None
    }
}

fn time_factor(minutes: Option<u32>, tables: &Tables) -> Result<f64, GradeError> {
    match minutes {
        None | Some(0) => Ok(tables.time.none),
        Some(m) => tables
            .time
            .brackets
            .iter()
            .find(|b| b.max_minutes.map_or(true, |max| m <= max))
            .map(|b| b.factor)
            .ok_or(GradeError::NoOpenEndedBracket),
    }
}

fn stakes_factor(priority: Option<u8>, tables: &Tables) -> Result<f64, GradeError> {
    match priority {
        None => Ok(tables.stakes.none),
        Some(p) => tables
            .stakes
            .by_priority
            .get(&p.to_string())
            .copied()
            .ok_or(GradeError::UnknownPriority(p)),
    }
}

/// Half-up rounding that is exact for the table values (multiples of 1/2^k).
/// The tiny epsilon guards against products such as 0.1-style binary noise.
fn round_half_up(x: f64) -> i64 {
    (x + 0.5 + 1e-9).floor() as i64
}

pub fn grade(item: &Item, outcome: Outcome, tables: &Tables) -> Result<Grade, GradeError> {
    let (g, source) = resolve_grade(item, tables)?;
    let punishable = source != GradeSource::Untagged;
    let d = tables.difficulty[&g];
    let t = time_factor(item.estimate_minutes, tables)?;
    let s = stakes_factor(item.priority, tables)?;
    let w = d * t * s;
    let favor = if outcome == Outcome::Done { round_half_up(tables.favor_per_w * w) } else { 0 };
    let debt = if outcome == Outcome::Missed && punishable { round_half_up(tables.debt_per_w * w) } else { 0 };
    Ok(Grade { grade: g, grade_source: source, punishable, d, t, s, w, favor, debt })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bracket_word_rules() {
        assert_eq!(bracket_word("Meditate (medium)"), Some("medium".into()));
        assert_eq!(bracket_word("Journal (easy)  "), Some("easy".into()));
        assert_eq!(bracket_word("Write (medium) report"), None);
        assert_eq!(bracket_word("Odd (two words)"), None);
    }
}
