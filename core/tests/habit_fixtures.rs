//! Runs every case in fixtures/habits/*.json against the Rust habit rules.

use kwezt_core::habits::{run_fixture, HabitTables};
use serde_json::Value;

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Number(x), Value::Number(y)) => (x.as_f64().unwrap() - y.as_f64().unwrap()).abs() < 1e-4,
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

#[test]
fn all_habit_fixtures_pass() {
    let tables = HabitTables::default();
    let suites = [
        ("day", include_str!("../../fixtures/habits/day.json")),
        ("occurrences", include_str!("../../fixtures/habits/occurrences.json")),
        ("occurrence", include_str!("../../fixtures/habits/occurrence.json")),
        ("frequency", include_str!("../../fixtures/habits/frequency.json")),
        ("growth", include_str!("../../fixtures/habits/growth.json")),
        ("reduction", include_str!("../../fixtures/habits/reduction.json")),
    ];
    let (mut total, mut failures) = (0, Vec::new());
    for (suite, text) in suites {
        let file: Value = serde_json::from_str(text).unwrap();
        for case in file["cases"].as_array().unwrap() {
            total += 1;
            let id = case["id"].as_str().unwrap_or("?");
            match run_fixture(suite, &tables, &case["input"]) {
                Err(e) => failures.push(format!("{suite}/{id}: error {e}")),
                Ok(got) => {
                    for (key, want) in case["expect"].as_object().unwrap() {
                        let g = got.get(key).cloned().unwrap_or(Value::Null);
                        if !same(&g, want) {
                            failures.push(format!("{suite}/{id}: {key} expected {want}, got {g}"));
                        }
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} of {total} failed:\n{}", failures.len(), failures.join("\n"));
    assert_eq!(total, 81);
}
