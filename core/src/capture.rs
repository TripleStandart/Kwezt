//! Quick-capture syntax: one line sets everything.
//!
//! `Fix bike #hard ~30m !1 @tomorrow +Home`
//! - `#word`  tag (grade words like `#hard` grade the task)
//! - `~30m`, `~2h`, `~1h30m`, `~45`  time estimate (bare number = minutes)
//! - `!1`..`!4`  priority, 1 = most urgent
//! - `@when`  due date, kept as typed for now (dates are resolved later)
//! - `+Name`  project
//!
//! Anything that does not parse stays part of the title, so nothing typed is lost.

use crate::grading::{Item, Kind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Captured {
    pub title: String,
    pub tags: Vec<String>,
    pub estimate_minutes: Option<u32>,
    pub priority: Option<u8>,
    pub due: Option<String>,
    pub project: Option<String>,
}

impl Captured {
    pub fn to_item(&self) -> Item {
        Item {
            kind: Kind::Task,
            title: self.title.clone(),
            tags: self.tags.clone(),
            estimate_minutes: self.estimate_minutes,
            priority: self.priority,
            r#override: None,
        }
    }
}

pub fn parse(line: &str) -> Captured {
    let mut c = Captured::default();
    let mut words = Vec::new();
    for tok in line.split_whitespace() {
        let mut chars = tok.chars();
        let rest: String = { chars.next(); chars.collect() };
        let handled = match tok.chars().next() {
            Some('#') if is_word(&rest) => {
                c.tags.push(rest.to_lowercase());
                true
            }
            Some('~') if c.estimate_minutes.is_none() => match parse_duration(&rest) {
                Some(m) => {
                    c.estimate_minutes = Some(m);
                    true
                }
                None => false,
            },
            Some('!') if c.priority.is_none() => match rest.parse::<u8>() {
                Ok(p @ 1..=4) => {
                    c.priority = Some(p);
                    true
                }
                _ => false,
            },
            Some('@') if c.due.is_none() && !rest.is_empty() => {
                c.due = Some(rest.clone());
                true
            }
            Some('+') if c.project.is_none() && is_word(&rest) => {
                c.project = Some(rest.clone());
                true
            }
            _ => false,
        };
        if !handled {
            words.push(tok);
        }
    }
    c.title = words.join(" ");
    c
}

fn is_word(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|ch| ch.is_alphanumeric() || ch == '-' || ch == '_')
}

/// `30m`, `2h`, `1h30m`, `1h30`, `45` -> minutes.
pub fn parse_duration(s: &str) -> Option<u32> {
    if s.is_empty() {
        return None;
    }
    if let Ok(m) = s.parse::<u32>() {
        return Some(m);
    }
    let lower = s.to_lowercase();
    let (hours, mins) = match lower.split_once('h') {
        Some((h, m)) => (h.parse::<u32>().ok()?, m.trim_end_matches('m')),
        None => (0, lower.strip_suffix('m')?),
    };
    let m = if mins.is_empty() { 0 } else { mins.parse::<u32>().ok()? };
    let total = hours * 60 + m;
    (total > 0).then_some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_line() {
        let c = parse("Fix bike #hard ~30m !1 @tomorrow +Home");
        assert_eq!(c.title, "Fix bike");
        assert_eq!(c.tags, vec!["hard"]);
        assert_eq!(c.estimate_minutes, Some(30));
        assert_eq!(c.priority, Some(1));
        assert_eq!(c.due.as_deref(), Some("tomorrow"));
        assert_eq!(c.project.as_deref(), Some("Home"));
    }

    #[test]
    fn durations() {
        assert_eq!(parse_duration("2h"), Some(120));
        assert_eq!(parse_duration("1h30m"), Some(90));
        assert_eq!(parse_duration("1h30"), Some(90));
        assert_eq!(parse_duration("45"), Some(45));
        assert_eq!(parse_duration("abc"), None);
        assert_eq!(parse_duration("0m"), None);
    }

    #[test]
    fn unparsed_tokens_stay_in_title() {
        let c = parse("Email Sam re: #1 issue !9 ~soon");
        assert_eq!(c.title, "Email Sam re: issue !9 ~soon");
        assert_eq!(c.tags, vec!["1"]);
        assert_eq!(c.priority, None);
    }

    #[test]
    fn only_first_of_each_marker() {
        let c = parse("A ~10m ~20m !2 !3");
        assert_eq!(c.estimate_minutes, Some(10));
        assert_eq!(c.priority, Some(2));
        assert_eq!(c.title, "A ~20m !3");
    }
}
