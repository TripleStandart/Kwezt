//! End-to-end: two "devices" (two data folders) on this computer pair with a code, then keep
//! in step over the network with `kwezt lan` and `kwezt sync`.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn kwezt(data: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_kwezt"))
        .args(args)
        .env("KWEZT_DATA_DIR", data)
        .env("KWEZT_LAN_PORT", "0")
        .env("KWEZT_LAN_SCAN_MS", "2000")
        .output()
        .unwrap();
    (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

fn spawn(data: &Path, args: &[&str]) -> Child {
    Command::new(env!("CARGO_BIN_EXE_kwezt"))
        .args(args)
        .env("KWEZT_DATA_DIR", data)
        .env("KWEZT_LAN_PORT", "0")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

/// Reads the child's output until a line contains `needle`; returns that line.
fn wait_line(child: &mut Child, needle: &str) -> String {
    let out = child.stdout.as_mut().unwrap();
    let mut r = BufReader::new(out);
    let mut line = String::new();
    loop {
        line.clear();
        if r.read_line(&mut line).unwrap() == 0 {
            panic!("process ended before printing '{needle}'");
        }
        if line.contains(needle) {
            return line;
        }
    }
}

fn balance(data: &Path) -> String {
    kwezt(data, &["balance"]).1
}

fn eventually(what: &str, mut ok: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(15);
    while Instant::now() < end {
        if ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    panic!("timed out waiting for {what}");
}

/// Pairs B into A's profile using the address `kwezt pair` prints (no discovery needed).
fn pair(a: &Path, b: &Path) {
    let mut p = spawn(a, &["pair"]);
    let line = wait_line(&mut p, "If it can't find this computer");
    let words: Vec<&str> = line.split_whitespace().collect();
    let pos = words.iter().position(|w| *w == "join").unwrap();
    let (code, addr) = (words[pos + 1], words[pos + 2].trim_end_matches(')'));
    let port = addr.rsplit(':').next().unwrap();
    let (ok, out) = kwezt(b, &["join", code, &format!("127.0.0.1:{port}")]);
    assert!(ok, "{out}");
    assert!(out.contains("Joined"), "{out}");
    assert!(p.wait().unwrap().success());
}

#[test]
fn pair_then_sync_by_address() {
    let (a, b, c) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    kwezt(a.path(), &["done", "Water plants #easy"]);
    kwezt(b.path(), &["done", "Fix bike #hard"]);

    // A wrong code gets nothing and ends the window.
    let mut p = spawn(a.path(), &["pair"]);
    let line = wait_line(&mut p, "If it can't find this computer");
    let port = line.split_whitespace().find(|w| w.contains(':')).unwrap().trim_end_matches(')').rsplit(':').next().unwrap().to_string();
    let (ok, out) = kwezt(b.path(), &["join", "11-111-111", &format!("127.0.0.1:{port}")]);
    assert!(!ok, "{out}");
    let _ = p.kill();

    pair(a.path(), b.path());
    assert!(balance(a.path()).contains("Favor 40"));
    assert!(balance(b.path()).contains("Favor 40"));
    assert_eq!(kwezt(a.path(), &["profile"]).1.lines().nth(1), kwezt(b.path(), &["profile"]).1.lines().nth(1));

    // A runs the service; B reaches it by address and new events flow both ways.
    let mut svc = spawn(a.path(), &["lan"]);
    let port = wait_line(&mut svc, "Listening on port").split_whitespace().last().unwrap().trim_end_matches('.').to_string();
    kwezt(b.path(), &["done", "Read #easy"]);
    let (ok, out) = kwezt(b.path(), &["peer", "add", &format!("127.0.0.1:{port}")]);
    assert!(ok, "{out}");
    let (ok, out) = kwezt(b.path(), &["sync"]);
    assert!(ok && out.contains("1 event out"), "{out}");
    assert!(balance(a.path()).contains("Favor 50"));

    // A device of another profile is refused and learns nothing.
    kwezt(c.path(), &["peer", "add", &format!("127.0.0.1:{port}")]);
    let (_, out) = kwezt(c.path(), &["sync"]);
    assert!(out.contains("Could not reach"), "{out}");
    assert!(balance(c.path()).contains("Favor 0"));
    let _ = svc.kill();
}

/// Uses real mDNS discovery: needs a network interface with multicast (CI runners and home
/// networks have one). Run with `cargo test -- --ignored`.
#[test]
#[ignore]
fn discovery_finds_devices_and_pushes_live() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // Pair by discovery: join without an address.
    let mut p = spawn(a.path(), &["pair"]);
    let line = wait_line(&mut p, "On the new device");
    let code = line.split_whitespace().last().unwrap().to_string();
    let (ok, out) = kwezt(b.path(), &["join", &code]);
    assert!(ok, "{out}");
    assert!(p.wait().unwrap().success());

    // Both run the service; an event on one shows up on the other within seconds.
    std::fs::remove_file(b.path().join("peers.json")).ok();
    std::fs::remove_file(a.path().join("peers.json")).ok();
    let mut sa = spawn(a.path(), &["lan"]);
    let mut sb = spawn(b.path(), &["lan"]);
    wait_line(&mut sa, "Listening");
    wait_line(&mut sb, "Listening");
    kwezt(a.path(), &["done", "Meditate (medium)"]);
    eventually("B to receive A's event", || balance(b.path()).contains("Favor 20"));
    kwezt(b.path(), &["spend", "5", "tea"]);
    eventually("A to receive B's event", || balance(a.path()).contains("Favor 15"));
    let _ = sa.kill();
    let _ = sb.kill();

    // One-shot sync finds a running device by itself.
    let mut sa = spawn(a.path(), &["lan"]);
    wait_line(&mut sa, "Listening");
    std::fs::remove_file(b.path().join("peers.json")).ok();
    kwezt(b.path(), &["done", "Walk #easy"]);
    let (_, out) = kwezt(b.path(), &["sync"]);
    assert!(out.contains("1 event out"), "{out}");
    let _ = sa.kill();
}

#[test]
fn sync_interval_is_kept_with_other_settings() {
    let d = tempfile::tempdir().unwrap();
    let (ok, out) = kwezt(d.path(), &["lan", "every", "30"]);
    assert!(ok && out.contains("every 30 minutes"), "{out}");
    let (ok, _) = kwezt(d.path(), &["sync", d.path().join("folder").to_str().unwrap()]);
    assert!(ok);
    let cfg = std::fs::read_to_string(d.path().join("config.json")).unwrap();
    assert!(cfg.contains("\"auto_sync_minutes\": 30"), "{cfg}");
    let (ok, out) = kwezt(d.path(), &["lan", "every", "0"]);
    assert!(ok && out.contains("off"), "{out}");
    let (ok, out) = kwezt(d.path(), &["lan", "nonsense"]);
    assert!(!ok && out.contains("kwezt lan install"), "{out}");
}
