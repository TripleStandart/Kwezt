//! Synced settings, custom views (filter, sort, group), tags and the list of tasks that go into
//! the phone calendar.
//!
//! Settings travel in the ledger like tasks: an `ItemSet` event whose item id is `set:<name>`
//! and whose single field `value` holds any JSON. The newest write wins, so every device ends up
//! with the same views and theme after a sync. `items::tasks` skips these ids.

use crate::items::{Task, Urgency, GRADE_WORDS};
use crate::ledger::{Event, EventKind};
use chrono::{Duration, NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const SETTING_PREFIX: &str = "set:";

/// Every synced setting, newest value per name.
pub fn settings(events: &[Event]) -> BTreeMap<String, Value> {
    let mut sorted: Vec<&Event> = events.iter().collect();
    sorted.sort_by(|a, b| a.at_ms.cmp(&b.at_ms).then_with(|| a.id.cmp(&b.id)));
    let mut out = BTreeMap::new();
    for e in sorted {
        if let EventKind::ItemSet { item, fields } = &e.kind {
            if let Some(name) = item.strip_prefix(SETTING_PREFIX) {
                if let Some(v) = fields.get("value") {
                    out.insert(name.to_string(), v.clone());
                }
            }
        }
    }
    out
}

/// The event that saves one setting (null removes it).
pub fn setting_event(device: &str, name: &str, value: Value) -> Event {
    let mut fields = Map::new();
    fields.insert("value".into(), value);
    Event::new(device, EventKind::ItemSet { item: format!("{SETTING_PREFIX}{name}"), fields })
}

/// A saved view: which tasks, in which order, in which groups. Every field is optional, so a
/// view saved by a newer version still opens in an older one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewSpec {
    pub name: String,
    /// Show only tasks with at least one of these tags (empty = any).
    pub tags: Vec<String>,
    /// Hide tasks with any of these tags.
    pub exclude_tags: Vec<String>,
    /// Show only these projects (empty = any; "" = tasks without a project).
    pub projects: Vec<String>,
    /// Show only these difficulties (trivial..epic; untagged counts as easy).
    pub grades: Vec<String>,
    /// Show only these priorities (1..4; tasks without one count as 3).
    pub priorities: Vec<u8>,
    /// any, overdue, today, week (today to 7 days ahead), dated, nodate.
    pub when: String,
    /// any, only, hide.
    pub habits: String,
    /// open (default), done, all.
    pub state: String,
    /// Words that must all appear in the title (case does not matter).
    pub text: String,
    /// urgency (default), due, priority, title, newest, worth, length.
    pub sort: String,
    /// none (default), project, tag, day, priority, grade, urgency.
    pub group: String,
}

fn grade_of(t: &Task) -> &str {
    t.tags.iter().map(String::as_str).find(|g| GRADE_WORDS.contains(g)).unwrap_or("easy")
}

fn grade_rank(g: &str) -> usize {
    GRADE_WORDS.iter().position(|w| *w == g).unwrap_or(1)
}

fn urgency_of(t: &Task, today: NaiveDate) -> (Urgency, Option<NaiveDate>) {
    let overdue = t.missed.keys().any(|k| !t.done.contains_key(k));
    let next = t.current(today);
    let day = if t.due_day.is_some() { next.as_ref().map(|(_, d)| *d) } else { None };
    let urgent_prio = t.priority.is_some_and(|p| p <= 2);
    let u = match day {
        _ if overdue => Urgency::Overdue,
        Some(d) if d <= today => Urgency::Today,
        Some(d) if d == today + Duration::days(1) => Urgency::Important,
        None if urgent_prio => Urgency::Important,
        Some(d) if d <= today + Duration::days(7) => Urgency::Soon,
        _ => Urgency::Later,
    };
    (u, day)
}

fn urgency_label(u: Urgency) -> &'static str {
    match u {
        Urgency::Overdue => "Overdue",
        Urgency::Today => "Today",
        Urgency::Important => "Important",
        Urgency::Soon => "This week",
        Urgency::Later => "Later",
    }
}

fn priority_label(p: Option<u8>) -> String {
    match p.unwrap_or(3) {
        1 => "Urgent".into(),
        2 => "Important".into(),
        3 => "Normal".into(),
        _ => "Low".into(),
    }
}

/// A group of a view: its heading and the tasks in it, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Group<'a> {
    pub name: String,
    pub tasks: Vec<&'a Task>,
}

fn done_today(t: &Task, today: NaiveDate) -> bool {
    t.occurrences(today, today).iter().any(|(k, _)| t.done.contains_key(k))
}

/// Applies a view to the task list. `worth` gives the Favor a task pays (for sorting by worth).
pub fn apply<'a>(list: &'a [Task], spec: &ViewSpec, today: NaiveDate, worth: &dyn Fn(&Task) -> i64) -> Vec<Group<'a>> {
    let words: Vec<String> = spec.text.split_whitespace().map(str::to_lowercase).collect();
    let mut picked: Vec<(&Task, Urgency, Option<NaiveDate>)> = list
        .iter()
        .filter(|t| !t.deleted)
        .filter(|t| match spec.state.as_str() {
            "done" => t.is_finished() || done_today(t, today),
            "all" => true,
            _ => !t.is_finished(),
        })
        .filter(|t| spec.tags.is_empty() || t.tags.iter().any(|g| spec.tags.contains(g)))
        .filter(|t| !t.tags.iter().any(|g| spec.exclude_tags.contains(g)))
        .filter(|t| spec.projects.is_empty() || spec.projects.contains(&t.project.clone().unwrap_or_default()))
        .filter(|t| spec.grades.is_empty() || spec.grades.iter().any(|g| g == grade_of(t)))
        .filter(|t| spec.priorities.is_empty() || spec.priorities.contains(&t.priority.unwrap_or(3)))
        .filter(|t| match spec.habits.as_str() {
            "only" => t.habit,
            "hide" => !t.habit,
            _ => true,
        })
        .filter(|t| {
            let title = t.title.to_lowercase();
            words.iter().all(|w| title.contains(w.as_str()))
        })
        .map(|t| {
            let (u, d) = urgency_of(t, today);
            (t, u, d)
        })
        .filter(|(t, u, d)| match spec.when.as_str() {
            "overdue" => *u == Urgency::Overdue,
            "today" => *u == Urgency::Overdue || d.is_some_and(|d| d <= today),
            "week" => *u == Urgency::Overdue || d.is_some_and(|d| d <= today + Duration::days(7)),
            "dated" => t.due_day.is_some(),
            "nodate" => t.due_day.is_none(),
            _ => true,
        })
        .collect();

    let by_due = |a: &(&Task, Urgency, Option<NaiveDate>), b: &(&Task, Urgency, Option<NaiveDate>)| {
        a.2.is_none()
            .cmp(&b.2.is_none())
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.0.due_time.is_none().cmp(&b.0.due_time.is_none()))
            .then_with(|| a.0.due_time.cmp(&b.0.due_time))
    };
    picked.sort_by(|a, b| {
        let first = match spec.sort.as_str() {
            "due" => by_due(a, b),
            "priority" => a.0.priority.unwrap_or(3).cmp(&b.0.priority.unwrap_or(3)).then_with(|| by_due(a, b)),
            "title" => a.0.title.to_lowercase().cmp(&b.0.title.to_lowercase()),
            "newest" => b.0.created_ms.cmp(&a.0.created_ms),
            "worth" => worth(b.0).cmp(&worth(a.0)),
            "length" => a.0.estimate_minutes.unwrap_or(u32::MAX).cmp(&b.0.estimate_minutes.unwrap_or(u32::MAX)),
            _ => a.1.cmp(&b.1).then_with(|| a.0.priority.unwrap_or(9).cmp(&b.0.priority.unwrap_or(9))).then_with(|| by_due(a, b)),
        };
        first.then_with(|| a.0.title.cmp(&b.0.title)).then_with(|| a.0.id.cmp(&b.0.id))
    });

    // Groups keep the order of their first task, except for kinds with a natural order.
    let mut groups: Vec<(String, (u64, String), Vec<&Task>)> = Vec::new();
    for (t, u, d) in &picked {
        let keys: Vec<(String, (u64, String))> = match spec.group.as_str() {
            "project" => vec![match &t.project {
                Some(p) => (p.clone(), (0, p.to_lowercase())),
                None => ("No project".into(), (1, String::new())),
            }],
            "tag" => {
                let tags: Vec<&String> = t.tags.iter().filter(|g| !GRADE_WORDS.contains(&g.as_str())).collect();
                if tags.is_empty() {
                    vec![("No tag".into(), (1, String::new()))]
                } else {
                    tags.into_iter().map(|g| (format!("#{g}"), (0, g.to_lowercase()))).collect()
                }
            }
            "day" => vec![match d {
                Some(day) if *day < today => ("Overdue".into(), (0, String::new())),
                Some(day) => (day.format("%a %d %b").to_string(), (1, day.to_string())),
                None if *u == Urgency::Overdue => ("Overdue".into(), (0, String::new())),
                None => ("No date".into(), (2, String::new())),
            }],
            "priority" => vec![(priority_label(t.priority), (t.priority.unwrap_or(3) as u64, String::new()))],
            "grade" => {
                let g = grade_of(t);
                let mut name = g.to_string();
                name[..1].make_ascii_uppercase();
                vec![(name, (grade_rank(g) as u64, String::new()))]
            }
            "urgency" => vec![(urgency_label(*u).into(), (*u as u64, String::new()))],
            _ => vec![(String::new(), (0, String::new()))],
        };
        for (name, order) in keys {
            match groups.iter_mut().find(|g| g.0 == name) {
                Some(g) => g.2.push(t),
                None => groups.push((name, order, vec![t])),
            }
        }
    }
    groups.sort_by(|a, b| a.1.cmp(&b.1));
    groups.into_iter().map(|(name, _, tasks)| Group { name, tasks }).collect()
}

/// Tags (without difficulty words) and projects in use on open tasks, with how many tasks each.
pub fn tags_and_projects(list: &[Task]) -> (Vec<(String, usize)>, Vec<(String, usize)>) {
    let mut tags: BTreeMap<String, usize> = BTreeMap::new();
    let mut projects: BTreeMap<String, usize> = BTreeMap::new();
    for t in list.iter().filter(|t| !t.deleted && !t.is_finished()) {
        for g in t.tags.iter().filter(|g| !GRADE_WORDS.contains(&g.as_str())) {
            *tags.entry(g.clone()).or_default() += 1;
        }
        if let Some(p) = &t.project {
            *projects.entry(p.clone()).or_default() += 1;
        }
    }
    (tags.into_iter().collect(), projects.into_iter().collect())
}

/// One task occurrence to show in the phone calendar.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CalendarItem {
    /// Stable per occurrence, so the phone updates the same event instead of adding a new one.
    pub key: String,
    pub title: String,
    pub day: NaiveDate,
    pub time: Option<NaiveTime>,
    pub minutes: u32,
    pub done: bool,
}

/// Dated task occurrences from `from` to `to` (finished ones too, marked done).
pub fn calendar_items(list: &[Task], from: NaiveDate, to: NaiveDate) -> Vec<CalendarItem> {
    let mut out = Vec::new();
    for t in list.iter().filter(|t| !t.deleted && t.due_day.is_some()) {
        for (key, day) in t.occurrences(from, to) {
            // Times after midnight (before 04:00) are the night after the Kwezt day.
            let calendar_day = if t.due_time.is_some() { t.due_at(day).date() } else { day };
            out.push(CalendarItem {
                key: format!("{}:{key}", t.id),
                title: t.title.clone(),
                day: calendar_day,
                time: t.due_time,
                minutes: t.estimate_minutes.unwrap_or(30).clamp(5, 24 * 60),
                done: t.done.contains_key(&key),
            });
        }
    }
    out.sort_by(|a, b| a.day.cmp(&b.day).then_with(|| a.time.cmp(&b.time)).then_with(|| a.key.cmp(&b.key)));
    out
}

/// The views the app starts with (the person can change or remove them).
pub fn default_views() -> Vec<ViewSpec> {
    vec![
        ViewSpec { name: "By project".into(), group: "project".into(), ..Default::default() },
        ViewSpec { name: "Quick wins".into(), grades: vec!["trivial".into(), "easy".into()], sort: "length".into(), habits: "hide".into(), ..Default::default() },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{capture, items};

    fn day(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn list(lines: &[&str]) -> Vec<Task> {
        let mut events = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            let (f, _) = items::fields_from(&capture::parse(l), day("2026-12-02"));
            let mut e = items::new_task_event("dev", f);
            e.at_ms = i as i64;
            events.push(e);
        }
        events.push(setting_event("dev", "views", serde_json::json!([{"name": "x"}])));
        items::tasks(&events)
    }

    #[test]
    fn settings_are_not_tasks() {
        let mut events = vec![setting_event("dev", "theme", serde_json::json!({"gold": "#fff"}))];
        events[0].at_ms = 1;
        let mut later = setting_event("dev", "theme", serde_json::json!({"gold": "#000"}));
        later.at_ms = 2;
        events.push(later);
        assert!(items::tasks(&events).is_empty());
        assert_eq!(settings(&events)["theme"]["gold"], "#000");
    }

    #[test]
    fn filters_sorts_and_groups() {
        let l = list(&[
            "Bike #hard +Home #outside @today",
            "Read #trivial #calm",
            "Taxes !1 +Admin @fri",
            "Walk #outside",
        ]);
        assert_eq!(l.len(), 4);
        let today = day("2026-12-02");
        let w = |_: &Task| 0;
        let spec = ViewSpec { tags: vec!["outside".into()], ..Default::default() };
        let g = apply(&l, &spec, today, &w);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].tasks.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Bike", "Walk"]);

        let spec = ViewSpec { group: "project".into(), sort: "title".into(), ..Default::default() };
        let g = apply(&l, &spec, today, &w);
        let names: Vec<&str> = g.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Admin", "Home", "No project"]);
        assert_eq!(g[2].tasks.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Read", "Walk"]);

        let spec = ViewSpec { when: "nodate".into(), grades: vec!["trivial".into()], ..Default::default() };
        assert_eq!(apply(&l, &spec, today, &w)[0].tasks[0].title, "Read");

        let spec = ViewSpec { group: "tag".into(), ..Default::default() };
        let names: Vec<String> = apply(&l, &spec, today, &w).into_iter().map(|g| g.name).collect();
        assert_eq!(names, ["#calm", "#outside", "No tag"]);

        let (tags, projects) = tags_and_projects(&l);
        assert_eq!(tags, [("calm".to_string(), 1), ("outside".to_string(), 2)]);
        assert_eq!(projects.len(), 2);
    }

    #[test]
    fn calendar_items_have_stable_keys() {
        let l = list(&["Gym @mon @18:00 *weekly ~1h", "Undated"]);
        let items = calendar_items(&l, day("2026-12-01"), day("2026-12-20"));
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].minutes, 60);
        assert!(items[0].key.ends_with(":2026-12-07"));
    }
}
