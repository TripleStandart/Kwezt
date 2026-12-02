//! End-to-end: built-in task commands, calendar views, timer and pomodoro.

use std::process::Command;

fn kwezt(data: &std::path::Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_kwezt"))
        .args(args)
        .env("KWEZT_DATA_DIR", data)
        .env("KWEZT_NO_NOTIFY", "1")
        .env("KWEZT_POMODORO_SECONDS_PER_MIN", "0")
        .output()
        .unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
}

#[test]
fn tasks_calendar_and_timers() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let (ok, t) = kwezt(p, &["add", "Fix bike #hard ~30m @tomorrow @14:00 ^1h +Home"]);
    assert!(ok && t.contains("Added: Fix bike") && t.contains("+38 / -23") && t.contains("reminder 1h before"), "{t}");
    let (ok, t) = kwezt(p, &["add", "Read a book"]);
    assert!(ok && t.contains("no date"), "{t}");
    let (_, t) = kwezt(p, &["list"]);
    assert!(t.contains("Upcoming:") && t.contains("Fix bike") && t.contains("No date:") && t.contains("Read a book"), "{t}");
    let (_, t) = kwezt(p, &["week", "+1"]);
    assert!(t.starts_with("Week "), "{t}");
    let (_, t) = kwezt(p, &["month"]);
    assert!(t.contains("Mon  Tue  Wed"), "{t}");
    let (ok, t) = kwezt(p, &["edit", "book", "@today", "#medium"]);
    assert!(ok && t.contains("Changed: Read a book"), "{t}");
    let (_, t) = kwezt(p, &["today"]);
    assert!(t.contains("[ ] Read a book"), "{t}");
    let (ok, t) = kwezt(p, &["done", "book"]);
    assert!(ok && t.contains("Quest complete: Read a book  +20 Favor"), "{t}");
    let (ok, t) = kwezt(p, &["done", "Walk the dog"]);
    assert!(ok && t.contains("Quest complete: Walk the dog  +10 Favor"), "ad-hoc tasks still work: {t}");
    let (_, t) = kwezt(p, &["balance"]);
    assert!(t.contains("Favor 30"), "{t}");
    let (ok, t) = kwezt(p, &["remind"]);
    assert!(ok && t.contains("Next reminder:") && t.contains("Fix bike"), "{t}");
    let (ok, _) = kwezt(p, &["timer", "start", "bike"]);
    assert!(ok);
    let (ok, t) = kwezt(p, &["timer", "start"]);
    assert!(!ok && t.contains("already running"), "{t}");
    let (ok, t) = kwezt(p, &["timer", "stop"]);
    assert!(ok && t.contains("Timer stopped: 0 min on \"Fix bike\""), "{t}");
    let (ok, t) = kwezt(p, &["pomodoro", "bike", "2", "1", "2"]);
    assert!(ok && t.contains("Round 2 done. Focus today: 4 min."), "{t}");
    let (ok, t) = kwezt(p, &["delete", "bike"]);
    assert!(ok && t.contains("Deleted: Fix bike"), "{t}");
    let (_, t) = kwezt(p, &["list"]);
    assert!(t.contains("No open tasks"), "{t}");
}
