//! End-to-end: the `kwezt sp` commands against a fake Super Productivity server.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::sync::{Arc, Mutex};

/// Fake SP: answers /tasks with whatever `tasks` holds right now, /tags with two tags.
fn fake_sp(tasks: Arc<Mutex<String>>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let (status, body) = if !req.contains("Authorization: Bearer good") {
                (401, r#"{"ok":false,"error":{"code":"UNAUTHORIZED","message":"Invalid token"}}"#.to_string())
            } else if req.starts_with("GET /tasks") {
                (200, format!(r#"{{"ok":true,"data":{}}}"#, tasks.lock().unwrap()))
            } else if req.starts_with("GET /tags") {
                (200, r#"{"ok":true,"data":[{"id":"t1","title":"hard"},{"id":"t2","title":"Home"}]}"#.to_string())
            } else {
                (404, r#"{"ok":false,"error":{"code":"NOT_FOUND","message":"no"}}"#.to_string())
            };
            let reply = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\n\r\n{body}", body.len());
            let _ = s.write_all(reply.as_bytes());
        }
    });
    addr
}

fn kwezt(data: &std::path::Path, addr: &str, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_kwezt"))
        .args(args)
        .env("KWEZT_DATA_DIR", data)
        .env("KWEZT_SP_ADDR", addr)
        .output()
        .unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
}

#[test]
fn connect_pull_list() {
    let data = tempfile::tempdir().unwrap();
    let tasks = Arc::new(Mutex::new(
        r#"[{"id":"a","title":"Fix bike","isDone":false,"tagIds":["t1","t2"],"timeEstimate":1800000,"subTaskIds":[]},
            {"id":"old","title":"Done long ago","isDone":true,"doneOn":1000,"tagIds":[],"subTaskIds":[]}]"#
            .to_string(),
    ));
    let addr = fake_sp(tasks.clone());

    let (ok, text) = kwezt(data.path(), &addr, &["sp", "connect", "wrong"]);
    assert!(!ok && text.contains("refused the token"), "{text}");

    let (ok, text) = kwezt(data.path(), &addr, &["sp", "connect", "good"]);
    assert!(ok && text.contains("1 open task"), "{text}");

    let (ok, text) = kwezt(data.path(), &addr, &["sp", "list"]);
    assert!(ok && text.contains("Fix bike  [hard] +38 Favor, miss -23 Debt"), "{text}");

    let (_, text) = kwezt(data.path(), &addr, &["sp", "pull"]);
    assert!(text.contains("Nothing new"), "old finished tasks must not pay: {text}");

    let done_on = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() + 5_000;
    *tasks.lock().unwrap() = format!(
        r#"[{{"id":"a","title":"Fix bike","isDone":true,"doneOn":{done_on},"tagIds":["t1","t2"],"timeEstimate":1800000,"subTaskIds":[]}}]"#
    );
    let (ok, text) = kwezt(data.path(), &addr, &["sp", "pull"]);
    assert!(ok && text.contains("Quest complete: Fix bike  +38 Favor") && text.contains("Favor 38"), "{text}");
    let (_, text) = kwezt(data.path(), &addr, &["sp", "pull"]);
    assert!(text.contains("Nothing new") && text.contains("Favor 38"), "pull twice must not pay twice: {text}");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(data.path().join("config.json")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    let (ok, _) = kwezt(data.path(), &addr, &["sp", "disconnect"]);
    assert!(ok);
    let (ok, text) = kwezt(data.path(), &addr, &["sp", "pull"]);
    assert!(!ok && text.contains("not linked"), "{text}");
}
