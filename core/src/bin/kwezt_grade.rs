//! Fixture adapter: reads {"tables": ..., "input": ...} on stdin, prints the grade as JSON.
//! Used by `python3 fixtures/check.py --impl "core/target/release/kwezt-grade"`.

use kwezt_core::grading::{grade, Item, Outcome, Tables};
use serde::Deserialize;
use std::io::Read;

#[derive(Deserialize)]
struct Input {
    #[serde(flatten)]
    item: Item,
    event: Outcome,
}

#[derive(Deserialize)]
struct Request {
    tables: Tables,
    input: Input,
}

fn main() {
    let mut buf = String::new();
    std::io::stdin().read_to_string(&mut buf).expect("read stdin");
    let req: Request = match serde_json::from_str(&buf) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("bad request: {e}");
            std::process::exit(2);
        }
    };
    match grade(&req.input.item, req.input.event, &req.tables) {
        Ok(g) => println!("{}", serde_json::to_string(&g).unwrap()),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
