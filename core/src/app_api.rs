//! A small JSON command interface to the core for app front ends (the Android app through JNI
//! today; the Godot desktop app later). Every call takes a command name and a JSON argument and
//! returns JSON: `{"ok":true,...}` or `{"ok":false,"error":"..."}`. Keeping one string-in,
//! string-out entry point keeps the native bridge tiny.
//!
//! Commands:
//! - `init` `{data_dir, device_name, inbox?}`: open (or create) this device's data. Must be first.
//! - `status`: profile, devices, balance, open tasks, service and pairing state, recent notes.
//! - `import_inbox`: turn quick-capture inbox lines into tasks (deterministic ids, so each line
//!   becomes exactly one task on every device).
//! - `service_start` / `service_stop`: the LAN background service (listen, announce, push,
//!   re-sync every `auto_sync_minutes`). Does nothing when automatic sync is off, or when another
//!   Kwezt program on this computer (`kwezt lan`) already syncs (`"background": true`).
//! - `get_auto_sync`: `{"minutes": n}` without reading the ledger.
//! - `last_change`: `{"at_ms": n}`, when events last arrived from another device (0 = not since
//!   start). Cheap, for front ends that poll to refresh their screens.
//! - `set_auto_sync` `{minutes}`: how often to sync on its own (0 = only "Sync now"). Local to
//!   this device; restarts a running service with the new interval.
//! - `sync_once` `{wait_ms?}`: look for this profile's devices and sync with each once.
//! - `pair_start` / `pair_cancel`: show a pairing code and wait for one device to join.
//! - `join` `{code, addr?}`: join the profile of the device showing `code`.
//! - `profile_name` `{name}`: rename the profile.

use crate::capture;
use crate::items;
use crate::lan::{self, pair, Peers};
use crate::ledger::{balance, now_ms, Event, EventKind, Ledger};
use crate::profile::Profile;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct State {
    node: lan::Node,
    inbox: Option<PathBuf>,
    service: Option<lan::Service>,
    pairing: Arc<Mutex<Value>>,
    notes: Arc<Mutex<VecDeque<Value>>>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn lock() -> std::sync::MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|p| p.into_inner())
}

/// Copies what a network call needs, then releases the lock.
fn snapshot() -> Result<(lan::Node, Arc<Mutex<VecDeque<Value>>>), String> {
    let mut guard = lock();
    let st = guard.as_mut().ok_or("call init first")?;
    let _ = import_inbox(st);
    Ok((st.node.clone(), st.notes.clone()))
}

fn err(msg: impl std::fmt::Display) -> Value {
    json!({"ok": false, "error": msg.to_string()})
}

/// The single entry point. Never panics across the boundary; errors come back as JSON.
pub fn call(cmd: &str, arg: &str) -> String {
    let arg: Value = serde_json::from_str(arg).unwrap_or(Value::Null);
    let out = std::panic::catch_unwind(|| dispatch(cmd, &arg)).unwrap_or_else(|_| err("internal error"));
    out.to_string()
}

fn dispatch(cmd: &str, arg: &Value) -> Value {
    if cmd == "init" {
        return init(arg).unwrap_or_else(err);
    }
    match cmd {
        // These talk to the network for seconds: they never hold the state lock meanwhile,
        // so `status` keeps answering (the app polls it to show progress).
        "sync_once" => return sync_once(arg).unwrap_or_else(err),
        "join" => return join(arg).unwrap_or_else(err),
        _ => {}
    }
    let mut guard = lock();
    let Some(st) = guard.as_mut() else { return err("call init first") };
    let r = match cmd {
        "status" => Ok(status(st)),
        "import_inbox" => import_inbox(st).map(|n| json!({"ok": true, "imported": n})),
        "finish_task" => finish_task(st, arg),
        "service_start" => service_start(st),
        "service_stop" => {
            if let Some(s) = st.service.take() {
                s.stop();
            }
            Ok(json!({"ok": true}))
        }
        "pair_start" => pair_start(st),
        "pair_cancel" => {
            *st.pairing.lock().unwrap() = json!({"state": "idle"});
            Ok(json!({"ok": true}))
        }
        "profile_name" => profile_name(st, arg),
        "set_auto_sync" => set_auto_sync(st, arg),
        "get_auto_sync" => Ok(json!({"ok": true, "minutes": lan::auto_sync_minutes(&st.node.data_dir)})),
        "last_change" => Ok(json!({"ok": true, "at_ms": last_change(&st.notes)})),
        other => Err(format!("unknown command {other}")),
    };
    r.unwrap_or_else(err)
}

/// Reads or creates the device id in `config.json` (same file and field as the `kwezt`
/// command, other fields kept).
fn device_id(dir: &std::path::Path) -> Result<String, String> {
    let path = dir.join("config.json");
    let mut cfg: Value = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({}));
    if let Some(id) = cfg.get("device_id").and_then(Value::as_str) {
        return Ok(id.to_string());
    }
    let id = uuid::Uuid::new_v4().to_string();
    cfg["device_id"] = json!(id);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(&path, serde_json::to_string_pretty(&cfg).unwrap_or_default()).map_err(|e| e.to_string())?;
    Ok(id)
}

fn init(arg: &Value) -> Result<Value, String> {
    let dir = PathBuf::from(arg.get("data_dir").and_then(Value::as_str).ok_or("data_dir missing")?);
    let device_name = arg.get("device_name").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(lan::device_name);
    let inbox = arg.get("inbox").and_then(Value::as_str).map(PathBuf::from);
    let device_id = device_id(&dir)?;
    let profile = Profile::load_or_create(&dir, &arg.get("profile_name").and_then(Value::as_str).unwrap_or("Me").to_string()).map_err(|e| e.to_string())?;
    let node = lan::Node { data_dir: dir, device_id, device_name, profile, app_version: env!("KWEZT_APP_VERSION").to_string() };
    let mut guard = lock();
    if let Some(old) = guard.take() {
        if let Some(s) = old.service {
            s.stop();
        }
    }
    let mut st = State {
        node,
        inbox,
        service: None,
        pairing: Arc::new(Mutex::new(json!({"state": "idle"}))),
        notes: Arc::new(Mutex::new(VecDeque::new())),
    };
    let _ = import_inbox(&mut st);
    let s = status(&st);
    *guard = Some(st);
    Ok(s)
}

fn note(notes: &Mutex<VecDeque<Value>>, v: Value) {
    if let Ok(mut n) = notes.lock() {
        n.push_back(v);
        while n.len() > 20 {
            n.pop_front();
        }
    }
}

fn last_change(notes: &Mutex<VecDeque<Value>>) -> i64 {
    notes
        .lock()
        .map(|n| {
            n.iter()
                .filter(|v| v.get("received").and_then(Value::as_u64).unwrap_or(0) > 0)
                .filter_map(|v| v.get("at_ms").and_then(Value::as_i64))
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0)
}

fn status(st: &State) -> Value {
    let ledger = st.node.ledger();
    let events = ledger.events().unwrap_or_default();
    let b = balance(&events);
    let open = items::tasks(&events).iter().filter(|t| !t.deleted && !t.is_finished()).count();
    let peers = Peers::load(&st.node.data_dir);
    let devices: Vec<Value> = peers
        .devices
        .iter()
        .map(|(id, i)| json!({"id": id, "name": i.name, "addr": i.addr, "last_sync_ms": i.last_sync_ms, "app": i.app}))
        .collect();
    json!({
        "ok": true,
        "profile": {"id": st.node.profile.id, "name": st.node.profile.name},
        "device": {"id": st.node.device_id, "name": st.node.device_name},
        "devices": devices,
        "balance": {"favor": b.favor, "debt": b.debt, "xp": b.xp},
        "open_tasks": open,
        "events": events.len(),
        "service": st.service.as_ref().map(|s| json!({"port": s.port})),
        "auto_sync_minutes": lan::auto_sync_minutes(&st.node.data_dir),
        "background": st.service.is_none() && lan::port_taken_locally(lan::DEFAULT_PORT),
        "pairing": st.pairing.lock().map(|p| p.clone()).unwrap_or(Value::Null),
        "notes": st.notes.lock().map(|n| n.iter().cloned().collect::<Vec<_>>()).unwrap_or_default(),
        "app": st.node.app_version,
    })
}

/// Quick-capture inbox lines (`{"id","text","created_ms",...}`, written by the Android capture
/// dialog) become built-in tasks. The event id comes from the line id, so importing twice, or
/// on two devices, still makes one task.
/// Finishes a built-in task or habit by id (the habits widget's tick). {"id": "..."} ->
/// {"ok":true,"title":..,"favor":N}. Same rules as finishing in the app.
fn finish_task(st: &mut State, v: &Value) -> Result<Value, String> {
    let id = v.get("id").and_then(Value::as_str).ok_or("missing id")?;
    let ledger = st.node.ledger();
    let list = crate::items::tasks(&ledger.events().map_err(|e| e.to_string())?);
    let t = list.iter().find(|t| t.id == id).ok_or("task not found")?;
    let today = (chrono::Local::now().naive_local() - chrono::Duration::hours(4)).date();
    if t.occurrences(today, today).iter().any(|(k, _)| t.done.contains_key(k)) && t.missed.keys().all(|k| t.done.contains_key(k)) {
        return Ok(json!({"ok": true, "title": t.title, "favor": 0, "already": true}));
    }
    let tables = crate::grading::Tables::default();
    let events = crate::items::finish(t, &st.node.device_id, crate::ledger::now_ms(), today, &tables)?;
    let key = events[0].id.rsplit(':').next().unwrap_or("").split('#').next().unwrap_or("").to_string();
    let rep = t.reps_of(&key) + 1;
    let mut favor = 0;
    for e in &events {
        if let crate::ledger::EventKind::TaskDone { favor: f, .. } = &e.kind {
            favor = *f;
        }
        ledger.append(e).map_err(|e| e.to_string())?;
    }
    Ok(json!({"ok": true, "title": t.title, "favor": favor, "rep": rep, "per_day": t.needed()}))
}

fn import_inbox(st: &mut State) -> Result<usize, String> {
    let Some(path) = &st.inbox else { return Ok(0) };
    let Ok(text) = std::fs::read_to_string(path) else { return Ok(0) };
    let ledger = st.node.ledger();
    let have: std::collections::HashSet<String> = ledger.records().map_err(|e| e.to_string())?.into_iter().map(|r| r.id).collect();
    let mut n = 0;
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let (Some(id), Some(txt)) = (v.get("id").and_then(Value::as_str), v.get("text").and_then(Value::as_str)) else { continue };
        let event_id = format!("inbox:{id}");
        if have.contains(&event_id) || txt.trim().is_empty() {
            continue;
        }
        let at = v.get("created_ms").and_then(Value::as_i64).unwrap_or_else(now_ms);
        let c = capture::parse(txt);
        let day = chrono::DateTime::from_timestamp_millis(at - 4 * 3_600_000).map(|t| t.date_naive()).unwrap_or_default();
        let (fields, _) = items::fields_from(&c, day);
        let item: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        ledger
            .append(&Event::with_id(event_id, &st.node.device_id, at, EventKind::ItemSet { item, fields }))
            .map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

fn service_start(st: &mut State) -> Result<Value, String> {
    if let Some(s) = &st.service {
        return Ok(json!({"ok": true, "port": s.port}));
    }
    let minutes = lan::auto_sync_minutes(&st.node.data_dir);
    if minutes == 0 {
        return Ok(json!({"ok": true, "off": true}));
    }
    if lan::port_taken_locally(lan::DEFAULT_PORT) {
        // `kwezt lan` (or another copy of the app) already syncs this computer.
        return Ok(json!({"ok": true, "background": true}));
    }
    let notes = st.notes.clone();
    let every = Duration::from_secs(u64::from(minutes) * 60);
    let svc = lan::Service::start_every(st.node.clone(), lan::DEFAULT_PORT, every, move |n| {
        let v = match n {
            lan::Note::Synced { peer, received, sent, .. } => json!({"at_ms": now_ms(), "kind": "synced", "device": peer.device_name, "received": received, "sent": sent}),
            lan::Note::Failed { what, error } => json!({"at_ms": now_ms(), "kind": "failed", "what": what, "error": error}),
            _ => return,
        };
        note(&notes, v);
    })
    .map_err(|e| e.to_string())?;
    let port = svc.port;
    st.service = Some(svc);
    Ok(json!({"ok": true, "port": port}))
}

fn sync_once(arg: &Value) -> Result<Value, String> {
    let (node, notes) = snapshot()?;
    let wait = Duration::from_millis(arg.get("wait_ms").and_then(Value::as_u64).unwrap_or(3000));
    let results = lan::sync_once(&node, wait).map_err(|e| e.to_string())?;
    let list: Vec<Value> = results
        .into_iter()
        .map(|r| match r.result {
            Ok(o) => json!({"device": o.peer.device_name, "received": o.received, "sent": o.sent}),
            Err(e) => json!({"device": r.name, "error": e.to_string()}),
        })
        .collect();
    for v in &list {
        let mut v = v.clone();
        v["at_ms"] = json!(now_ms());
        v["kind"] = json!(if v.get("error").is_some() { "failed" } else { "synced" });
        note(&notes, v);
    }
    Ok(json!({"ok": true, "results": list}))
}

fn pair_start(st: &mut State) -> Result<Value, String> {
    let window = pair::PairingWindow::open(pair::Code::random()).map_err(|e| e.to_string())?;
    let code = window.code.clone();
    let port = window.port();
    let daemon = lan::discovery::start().ok();
    if let Some(d) = &daemon {
        let _ = lan::discovery::announce(d, &format!("kwezt-pair-{}", code.slot), &st.node.device_id, port, &[("pc", &code.slot)]);
    }
    *st.pairing.lock().unwrap() = json!({"state": "waiting", "code": code.display(), "port": port});
    let (node, pairing, notes) = (st.node.clone(), st.pairing.clone(), st.notes.clone());
    std::thread::spawn(move || {
        let res = window.wait(Duration::from_secs(300), &node.profile, &node.ledger(), &node.hello());
        if let Some(d) = daemon {
            let _ = d.shutdown();
        }
        let v = match res {
            Ok(o) => {
                Peers::note(&node.data_dir, &o.peer, None);
                note(&notes, json!({"at_ms": now_ms(), "kind": "paired", "device": o.peer.device_name, "received": o.received}));
                json!({"state": "done", "device": o.peer.device_name, "received": o.received, "sent": o.sent})
            }
            Err(e) => json!({"state": "failed", "error": e.to_string()}),
        };
        if let Ok(mut p) = pairing.lock() {
            // A cancel in the meantime wins.
            if p.get("state").and_then(Value::as_str) == Some("waiting") {
                *p = v;
            }
        }
    });
    Ok(json!({"ok": true, "code": code.display(), "port": port}))
}

fn join(arg: &Value) -> Result<Value, String> {
    let code = arg
        .get("code")
        .and_then(Value::as_str)
        .and_then(pair::Code::parse)
        .ok_or("type the 8-digit code shown on your other device")?;
    let (node, notes) = snapshot()?;
    let addr: std::net::SocketAddr = match arg.get("addr").and_then(Value::as_str).filter(|a| !a.trim().is_empty()) {
        Some(a) => a.trim().parse().map_err(|_| format!("'{a}' is not an address like 192.168.1.20:40123"))?,
        None => {
            let daemon = lan::discovery::start().map_err(|e| e.to_string())?;
            let wait = Duration::from_millis(arg.get("wait_ms").and_then(Value::as_u64).unwrap_or(15_000));
            let found = pair::find_window(&daemon, &code, wait).map_err(|e| e.to_string())?;
            let _ = daemon.shutdown();
            found.ok_or("no device with that code found. Check both are on the same Wi-Fi and the code is still shown")?
        }
    };
    let (profile, o) = pair::join(addr, &code, &node.ledger(), &node.hello()).map_err(|e| e.to_string())?;
    profile.save(&node.data_dir).map_err(|e| e.to_string())?;
    Peers::note(&node.data_dir, &o.peer, Some(addr));
    note(&notes, json!({"at_ms": now_ms(), "kind": "joined", "device": o.peer.device_name, "received": o.received}));
    let mut guard = lock();
    if let Some(st) = guard.as_mut() {
        st.node.profile = profile.clone();
        // A running service still carries the old profile: restart it.
        if let Some(s) = st.service.take() {
            s.stop();
            let _ = service_start(st);
        }
    }
    Ok(json!({"ok": true, "profile": profile.name, "device": o.peer.device_name, "received": o.received, "sent": o.sent}))
}

fn set_auto_sync(st: &mut State, arg: &Value) -> Result<Value, String> {
    let minutes = arg.get("minutes").and_then(Value::as_u64).ok_or("minutes missing")?.min(24 * 60) as u32;
    lan::set_auto_sync_minutes(&st.node.data_dir, minutes).map_err(|e| e.to_string())?;
    let was_running = st.service.is_some();
    if let Some(s) = st.service.take() {
        s.stop();
    }
    if was_running && minutes > 0 {
        service_start(st)?;
    }
    Ok(json!({"ok": true, "minutes": minutes}))
}

fn profile_name(st: &mut State, arg: &Value) -> Result<Value, String> {
    let name = arg.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).ok_or("type a name")?;
    st.node.profile.name = name.to_string();
    st.node.profile.save(&st.node.data_dir).map_err(|e| e.to_string())?;
    Ok(json!({"ok": true, "name": name}))
}

/// The data folder given to `init`, if any.
pub fn data_dir() -> Option<PathBuf> {
    lock().as_ref().map(|s| s.node.data_dir.clone())
}

/// Used by the tests: the ledger of the initialised device.
pub fn ledger_for_tests() -> Option<Ledger> {
    lock().as_ref().map(|s| s.node.ledger())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: String) -> Value {
        serde_json::from_str(&s).unwrap()
    }

    #[test]
    fn init_import_status_and_errors() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = dir.path().join("inbox.jsonl");
        std::fs::write(&inbox, "{\"id\":\"ab-12\",\"text\":\"Buy milk #easy @tomorrow\",\"source\":\"tile\",\"created_ms\":1796200000000}\nnot json\n").unwrap();
        let data = dir.path().join("kwezt");
        let s = v(call("init", &json!({"data_dir": data, "device_name": "Phone", "inbox": inbox}).to_string()));
        assert_eq!(s["ok"], true, "{s}");
        assert_eq!(s["open_tasks"], 1);
        assert_eq!(s["device"]["name"], "Phone");
        // Importing again changes nothing.
        assert_eq!(v(call("import_inbox", "{}"))["imported"], 0);
        let events = ledger_for_tests().unwrap().events().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].id, "inbox:ab-12");
        // The habits widget's tick: pays once a day.
        let today = (chrono::Local::now().naive_local() - chrono::Duration::hours(4)).date();
        let (f, _) = crate::items::fields_from(&crate::capture::parse("Meditate #medium *daily @today"), today);
        let mut f = f;
        f.insert("habit".into(), json!(true));
        let e = crate::items::new_task_event("Phone", f);
        let EventKind::ItemSet { item, .. } = &e.kind else { unreachable!() };
        let hid = item.clone();
        ledger_for_tests().unwrap().append(&e).unwrap();
        let done = v(call("finish_task", &json!({"id": hid}).to_string()));
        assert_eq!(done["ok"], true, "{done}");
        assert!(done["favor"].as_i64().unwrap() > 0);
        assert_eq!(v(call("finish_task", &json!({"id": hid}).to_string()))["already"], true);
        assert_eq!(v(call("finish_task", "{\"id\":\"nope\"}"))["ok"], false);
        let events = ledger_for_tests().unwrap().events().unwrap();
        assert_eq!(events.len(), 3);
        // Same device id on the next start.
        let again = v(call("init", &json!({"data_dir": data}).to_string()));
        assert_eq!(again["device"]["id"], s["device"]["id"]);
        assert_eq!(v(call("nope", "{}"))["ok"], false);
        assert_eq!(v(call("join", "{\"code\":\"1\"}"))["ok"], false);
        let p = v(call("pair_start", "{}"));
        assert_eq!(p["ok"], true);
        assert_eq!(v(call("status", "{}"))["pairing"]["state"], "waiting");
        call("pair_cancel", "{}");
        assert_eq!(v(call("profile_name", "{\"name\":\"Ann\"}"))["name"], "Ann");

        // Join a PC's profile (a pairing window opened by the kwezt command there).
        let pc_dir = tempfile::tempdir().unwrap();
        let pc_profile = Profile::new("Claudius");
        let pc = lan::Node { data_dir: pc_dir.path().to_path_buf(), device_id: "PC".into(), device_name: "mint".into(), profile: pc_profile.clone(), app_version: "t".into() };
        pc.ledger().append(&Event::new("PC", EventKind::FavorSpent { amount: 0, reason: "x".into() })).unwrap();
        let window = pair::PairingWindow::open(pair::Code::parse("55-123-456").unwrap()).unwrap();
        let port = window.port();
        let pc2 = pc.clone();
        let t = std::thread::spawn(move || window.wait(Duration::from_secs(10), &pc2.profile, &pc2.ledger(), &pc2.hello()));
        let j = v(call("join", &json!({"code": "55123456", "addr": format!("127.0.0.1:{port}")}).to_string()));
        assert_eq!(j["ok"], true, "{j}");
        assert_eq!(j["profile"], "Claudius");
        assert_eq!(t.join().unwrap().unwrap().received, 3); // inbox task, habit, its tick
        let s = v(call("status", "{}"));
        assert_eq!(s["profile"]["id"], json!(pc_profile.id));
        assert_eq!(s["devices"][0]["name"], "mint");
        // The phone's task and habit reached the PC.
        assert_eq!(items::tasks(&pc.ledger().events().unwrap()).len(), 2);

        // Automatic sync interval: stored per device, 0 switches the service off.
        assert_eq!(s["auto_sync_minutes"], lan::DEFAULT_AUTO_SYNC_MINUTES);
        assert_eq!(v(call("set_auto_sync", "{\"minutes\":0}"))["ok"], true);
        assert_eq!(v(call("service_start", "{}"))["off"], true);
        assert_eq!(v(call("status", "{}"))["auto_sync_minutes"], 0);
        assert_eq!(v(call("set_auto_sync", "{\"minutes\":30}"))["minutes"], 30);
        assert_eq!(v(call("status", "{}"))["auto_sync_minutes"], 30);
        assert_eq!(v(call("set_auto_sync", "{}"))["ok"], false);
        assert_eq!(v(call("get_auto_sync", "{}"))["minutes"], 30);
        // The join above brought events in.
        assert!(v(call("last_change", "{}"))["at_ms"].as_i64().unwrap() > 0);
    }
}
