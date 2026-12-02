//! Fixture adapter: reads {"suite": ..., "tables": ..., "input": ...} on stdin and prints the
//! result as JSON. Used by `python3 fixtures/check_habits.py --impl "core/target/release/kwezt-habits"`.

use kwezt_core::habits::{run_fixture, HabitTables};
use serde_json::Value;
use std::io::Read;

fn main() {
    let mut buf = String::new();
    std::io::stdin().read_to_string(&mut buf).expect("read stdin");
    let result = serde_json::from_str::<Value>(&buf).map_err(|e| e.to_string()).and_then(|req| {
        let tables: HabitTables = serde_json::from_value(req["tables"].clone()).map_err(|e| e.to_string())?;
        run_fixture(req["suite"].as_str().unwrap_or(""), &tables, &req["input"])
    });
    match result {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("kwezt-habits: {e}");
            std::process::exit(2);
        }
    }
}
