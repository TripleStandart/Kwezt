//! Runs every case in fixtures/grading/cases.json against the Rust grader.

use kwezt_core::grading::{grade, Item, Outcome, Tables};
use serde_json::Value;

#[test]
fn all_grading_fixtures_pass() {
    let tables: Tables = serde_json::from_str(include_str!("../../fixtures/grading/tables.json")).unwrap();
    let suite: Value = serde_json::from_str(include_str!("../../fixtures/grading/cases.json")).unwrap();
    let cases = suite["cases"].as_array().unwrap();
    let mut failures = Vec::new();
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let item: Item = serde_json::from_value(case["input"].clone()).unwrap();
        let outcome: Outcome = serde_json::from_value(case["input"]["event"].clone()).unwrap();
        let got = serde_json::to_value(grade(&item, outcome, &tables).unwrap()).unwrap();
        for (key, want) in case["expect"].as_object().unwrap() {
            let g = &got[key];
            let same = match (g.as_f64(), want.as_f64()) {
                (Some(a), Some(b)) => (a - b).abs() < 1e-9,
                _ => g == want,
            };
            if !same {
                failures.push(format!("{id}: {key} expected {want}, got {g}"));
            }
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
    assert_eq!(cases.len(), 50);
}
