//! Local network sync: devices of the same profile on one network find each other and sync
//! directly, with or without a home server or a shared folder.
//!
//! - [`discovery`]: mDNS / DNS-SD announcements (`_kwezt._tcp.local.`).
//! - [`wire`]: encrypted, authenticated channel (Noise, keyed by the profile).
//! - [`proto`]: the sync conversation (summaries, ids, missing events).
//! - [`pair`]: bringing a new device into a profile with a short code (SPAKE2).
//!
//! A home server is simply a device that is always on and runs [`Service`]; it holds the same
//! full ledger as every phone and PC, so it is the place every device can always reach, but
//! never a single point of failure.

pub mod discovery;
pub mod pair;
pub mod proto;
pub mod wire;

use crate::ledger::{now_ms, Ledger};
use crate::profile::Profile;
use proto::{Hello, Outcome};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Default TCP port. If it is taken, a free port is used and announced instead.
pub const DEFAULT_PORT: u16 = 47821;
pub const PEERS_FILE: &str = "peers.json";

/// Automatic sync interval when nothing is set, in minutes.
pub const DEFAULT_AUTO_SYNC_MINUTES: u32 = 15;

/// How often this device syncs on its own, in minutes; 0 = never (only "Sync now"). Kept in
/// this device's `config.json` (`auto_sync_minutes`), never synced: each device picks its own.
pub fn auto_sync_minutes(dir: &Path) -> u32 {
    std::fs::read_to_string(dir.join("config.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("auto_sync_minutes").and_then(serde_json::Value::as_u64))
        .map(|m| m.min(24 * 60) as u32)
        .unwrap_or(DEFAULT_AUTO_SYNC_MINUTES)
}

/// Saves the automatic sync interval, keeping every other setting in `config.json`.
pub fn set_auto_sync_minutes(dir: &Path, minutes: u32) -> io::Result<()> {
    let path = dir.join("config.json");
    let mut cfg: serde_json::Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    cfg["auto_sync_minutes"] = serde_json::json!(minutes.min(24 * 60));
    std::fs::create_dir_all(dir)?;
    std::fs::write(&path, serde_json::to_string_pretty(&cfg).map_err(io::Error::other)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// True when another Kwezt program on this computer (usually `kwezt lan` running in the
/// background) already holds the sync port, so a second service would only compete with it.
pub fn port_taken_locally(port: u16) -> bool {
    matches!(TcpListener::bind(("0.0.0.0", port)), Err(e) if e.kind() == io::ErrorKind::AddrInUse)
}

/// This device, as the LAN code needs it.
#[derive(Clone)]
pub struct Node {
    pub data_dir: PathBuf,
    pub device_id: String,
    pub device_name: String,
    pub profile: Profile,
    pub app_version: String,
}

impl Node {
    pub fn ledger(&self) -> Ledger {
        Ledger::new(self.data_dir.join("events.jsonl"))
    }

    pub fn hello(&self) -> Hello {
        Hello {
            device_id: self.device_id.clone(),
            device_name: self.device_name.clone(),
            profile_id: self.profile.id.clone(),
            protocol: proto::PROTOCOL,
            app: self.app_version.clone(),
        }
    }
}

/// The computer's name (shown on other devices), e.g. "mint-desktop".
pub fn device_name() -> String {
    let from_env = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).ok();
    let from_file = || std::fs::read_to_string("/etc/hostname").ok();
    from_env
        .or_else(from_file)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Kwezt device".to_string())
}

/// Devices this one has synced with, and addresses typed in by hand. Kept per device, never
/// synced. Lets sync work where discovery can't (guest Wi-Fi, some phone hotspots).
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Peers {
    #[serde(default)]
    pub devices: BTreeMap<String, PeerInfo>,
    /// Addresses added with `kwezt peer add`, e.g. "192.168.1.20:47821".
    #[serde(default)]
    pub manual: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerInfo {
    pub name: String,
    pub addr: String,
    pub last_sync_ms: i64,
    #[serde(default)]
    pub app: String,
}

impl Peers {
    pub fn load(dir: &Path) -> Peers {
        std::fs::read_to_string(dir.join(PEERS_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{PEERS_FILE}.tmp"));
        std::fs::write(&tmp, serde_json::to_string_pretty(self).map_err(io::Error::other)?)?;
        std::fs::rename(tmp, dir.join(PEERS_FILE))
    }

    /// Records a successful sync (re-reads the file first: several syncs may run at once).
    pub fn note(dir: &Path, peer: &Hello, addr: Option<SocketAddr>) {
        static LOCK: Mutex<()> = Mutex::new(());
        let _g = LOCK.lock();
        let mut p = Peers::load(dir);
        let old_addr = p.devices.get(&peer.device_id).map(|i| i.addr.clone()).unwrap_or_default();
        p.devices.insert(
            peer.device_id.clone(),
            PeerInfo {
                name: peer.device_name.clone(),
                addr: addr.map(|a| a.to_string()).unwrap_or(old_addr),
                last_sync_ms: now_ms(),
                app: peer.app.clone(),
            },
        );
        let _ = p.save(dir);
    }
}

/// Syncs with the device at `addr` (this side starts the conversation).
pub fn sync_with(node: &Node, addr: SocketAddr) -> io::Result<Outcome> {
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(3))?;
    let tag = node.profile.tag()?;
    wire::write_preamble(&mut s, &["SYNC", &tag])?;
    let mut ch = wire::Channel::handshake(s, &node.profile.sync_psk()?, format!("kwezt-sync {tag}").as_bytes(), true)?;
    let out = proto::session(&mut ch, &node.ledger(), &node.hello(), true)?;
    Peers::note(&node.data_dir, &out.peer, Some(addr));
    Ok(out)
}

/// Answers one incoming connection.
pub fn handle(node: &Node, mut s: TcpStream) -> io::Result<Outcome> {
    let peer_ip = s.peer_addr().ok();
    s.set_read_timeout(Some(Duration::from_secs(10)))?;
    let words = wire::read_preamble(&mut s)?;
    let tag = node.profile.tag()?;
    if words.len() != 2 || words[0] != "SYNC" || words[1] != tag {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "not a sync request for this profile"));
    }
    let mut ch = wire::Channel::handshake(s, &node.profile.sync_psk()?, format!("kwezt-sync {tag}").as_bytes(), false)?;
    let out = proto::session(&mut ch, &node.ledger(), &node.hello(), false)?;
    // Remember the address the peer is reachable at: same IP, its announced port is unknown
    // here, so keep the old one if we have it.
    let known = Peers::load(&node.data_dir).devices.get(&out.peer.device_id).map(|i| i.addr.clone());
    let addr = match (known.and_then(|a| a.parse::<SocketAddr>().ok()), peer_ip) {
        (Some(k), Some(ip)) => Some(SocketAddr::new(ip.ip(), k.port())),
        _ => None,
    };
    Peers::note(&node.data_dir, &out.peer, addr);
    Ok(out)
}

/// One result of a one-shot LAN sync.
pub struct PeerResult {
    pub name: String,
    pub addr: SocketAddr,
    pub result: io::Result<Outcome>,
}

/// One-shot sync (`kwezt sync`): looks for this profile's devices for `wait`, adds the ones
/// remembered or typed in, and syncs with each. Devices only answer if they run the service.
pub fn sync_once(node: &Node, wait: Duration) -> io::Result<Vec<PeerResult>> {
    let tag = node.profile.tag()?;
    let peers = Peers::load(&node.data_dir);
    let mut targets: BTreeMap<String, (String, Vec<SocketAddr>)> = BTreeMap::new();
    if !wait.is_zero() {
        if let Ok(daemon) = discovery::start() {
            for f in discovery::scan(&daemon, wait, |_| false)? {
                if f.tag == tag && f.device_id != node.device_id && f.pairing_slot.is_none() {
                    let name = peers.devices.get(&f.device_id).map(|i| i.name.clone()).unwrap_or_else(|| f.device_id.clone());
                    targets.insert(f.device_id.clone(), (name, f.addrs));
                }
            }
            let _ = daemon.shutdown();
        }
    }
    for (id, info) in &peers.devices {
        if let Ok(a) = info.addr.parse::<SocketAddr>() {
            let entry = targets.entry(id.clone()).or_insert_with(|| (info.name.clone(), Vec::new()));
            if !entry.1.contains(&a) {
                entry.1.push(a);
            }
        }
    }
    let mut results = Vec::new();
    let mut done_ids = std::collections::HashSet::new();
    for (_, (name, addrs)) in targets {
        let mut last: Option<PeerResult> = None;
        for addr in addrs {
            let result = sync_with(node, addr);
            let ok = result.is_ok();
            if let Ok(o) = &result {
                done_ids.insert(o.peer.device_id.clone());
            }
            last = Some(PeerResult { name: name.clone(), addr, result });
            if ok {
                break;
            }
        }
        results.extend(last);
    }
    for m in &peers.manual {
        let Ok(addr) = m.parse::<SocketAddr>() else { continue };
        let result = sync_with(node, addr);
        if let Ok(o) = &result {
            if !done_ids.insert(o.peer.device_id.clone()) {
                continue;
            }
        }
        results.push(PeerResult { name: m.clone(), addr, result });
    }
    Ok(results)
}

/// What the background service reports.
#[derive(Debug)]
pub enum Note {
    Listening { port: u16 },
    Found { device_id: String },
    Synced { peer: Hello, received: usize, sent: usize, incoming: bool },
    Failed { what: String, error: String },
}

/// The background LAN service (`kwezt lan`, the desktop helper, later the Android service and
/// the home server): listens for this profile's devices, announces itself, syncs with every
/// device it finds, pushes new events within seconds, and re-syncs on a timer (every minute by
/// default; [`Service::start_every`] sets another interval).
pub struct Service {
    stop: Arc<AtomicBool>,
    threads: Vec<std::thread::JoinHandle<()>>,
    pub port: u16,
}

impl Service {
    pub fn start(node: Node, port: u16, notify: impl Fn(Note) + Send + Sync + 'static) -> io::Result<Service> {
        Service::start_every(node, port, Duration::from_secs(60), notify)
    }

    /// Like [`Service::start`], with a full re-sync every `every` (changes are still pushed
    /// within seconds, and newly seen devices synced at once).
    pub fn start_every(node: Node, port: u16, every: Duration, notify: impl Fn(Note) + Send + Sync + 'static) -> io::Result<Service> {
        let listener = TcpListener::bind(("0.0.0.0", port)).or_else(|_| TcpListener::bind(("0.0.0.0", 0)))?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let notify: Arc<dyn Fn(Note) + Send + Sync> = Arc::new(notify);
        notify(Note::Listening { port });
        let mut threads = Vec::new();

        // Incoming syncs.
        {
            let (node, stop, notify) = (node.clone(), stop.clone(), notify.clone());
            threads.push(std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((s, _)) => {
                            let (node, notify) = (node.clone(), notify.clone());
                            std::thread::spawn(move || {
                                let _ = s.set_nonblocking(false);
                                match handle(&node, s) {
                                    Ok(o) if o.received > 0 || o.sent > 0 => notify(Note::Synced { peer: o.peer, received: o.received, sent: o.sent, incoming: true }),
                                    Ok(_) => {}
                                    Err(e) => notify(Note::Failed { what: "incoming connection".into(), error: e.to_string() }),
                                }
                            });
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(100)),
                        Err(_) => std::thread::sleep(Duration::from_millis(500)),
                    }
                }
            }));
        }

        // Known addresses per device, filled by discovery and by peers.json.
        let known: Arc<Mutex<BTreeMap<String, Vec<SocketAddr>>>> = Arc::new(Mutex::new(BTreeMap::new()));
        let sync_all = {
            let (node, known, notify) = (node.clone(), known.clone(), notify.clone());
            move |only: Option<&str>| {
                let mut targets = known.lock().map(|k| k.clone()).unwrap_or_default();
                let peers = Peers::load(&node.data_dir);
                for (id, info) in &peers.devices {
                    if let Ok(a) = info.addr.parse::<SocketAddr>() {
                        let v = targets.entry(id.clone()).or_default();
                        if !v.contains(&a) {
                            v.push(a);
                        }
                    }
                }
                for (id, addrs) in targets {
                    if only.is_some_and(|o| o != id) {
                        continue;
                    }
                    let mut last_err = None;
                    for addr in addrs {
                        match sync_with(&node, addr) {
                            Ok(o) => {
                                if o.received > 0 || o.sent > 0 {
                                    notify(Note::Synced { peer: o.peer, received: o.received, sent: o.sent, incoming: false });
                                }
                                last_err = None;
                                break;
                            }
                            Err(e) => last_err = Some(e.to_string()),
                        }
                    }
                    if let Some(e) = last_err {
                        notify(Note::Failed { what: format!("sync with {id}"), error: e });
                    }
                }
            }
        };
        let sync_all = Arc::new(sync_all);

        // Announce and watch the network.
        match discovery::start() {
            Ok(daemon) => {
                let tag = node.profile.tag()?;
                let instance = format!("kwezt-{}", node.device_id.chars().take(8).collect::<String>());
                let fullname = discovery::announce(&daemon, &instance, &node.device_id, port, &[("t", &tag)])?;
                let (node, stop, known, notify, sync_all) = (node.clone(), stop.clone(), known.clone(), notify.clone(), sync_all.clone());
                threads.push(std::thread::spawn(move || {
                    let _ = discovery::watch(
                        &daemon,
                        || !stop.load(Ordering::Relaxed),
                        |f| {
                            if f.tag != tag || f.device_id == node.device_id || f.pairing_slot.is_some() {
                                return;
                            }
                            let new = known.lock().map(|mut k| k.insert(f.device_id.clone(), f.addrs.clone()).as_ref() != Some(&f.addrs)).unwrap_or(false);
                            if new {
                                notify(Note::Found { device_id: f.device_id.clone() });
                                let (s, id) = (sync_all.clone(), f.device_id.clone());
                                std::thread::spawn(move || s(Some(&id)));
                            }
                        },
                    );
                    discovery::withdraw(&daemon, &fullname);
                    let _ = daemon.shutdown();
                }));
            }
            Err(e) => notify(Note::Failed { what: "network discovery".into(), error: e.to_string() }),
        }

        // Push local changes quickly; full re-sync every `every`.
        {
            let (node, stop) = (node.clone(), stop.clone());
            threads.push(std::thread::spawn(move || {
                let ledger_path = node.ledger().path;
                let stamp = || std::fs::metadata(&ledger_path).map(|m| (m.len(), m.modified().ok())).ok();
                let mut last_stamp = stamp();
                let mut last_full = Instant::now();
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(500));
                    let now_stamp = stamp();
                    if now_stamp != last_stamp || last_full.elapsed() >= every {
                        // Let a burst of writes finish first.
                        std::thread::sleep(Duration::from_millis(300));
                        last_stamp = stamp();
                        last_full = Instant::now();
                        sync_all(None);
                        // Our own sync may have appended received events.
                        last_stamp = stamp().or(last_stamp);
                    }
                }
            }));
        }

        Ok(Service { stop, threads, port })
    }

    /// Stops the service and waits for its threads.
    pub fn stop(self) {
        self.stop.store(true, Ordering::Relaxed);
        for t in self.threads {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::{Event, EventKind};

    fn node(dir: &Path, dev: &str, profile: &Profile) -> Node {
        Node { data_dir: dir.to_path_buf(), device_id: dev.into(), device_name: format!("{dev}-pc"), profile: profile.clone(), app_version: "test".into() }
    }

    #[test]
    fn auto_sync_setting_keeps_other_settings() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(auto_sync_minutes(d.path()), DEFAULT_AUTO_SYNC_MINUTES);
        std::fs::write(d.path().join("config.json"), r#"{"device_id":"abc","sync_folder":"/x"}"#).unwrap();
        set_auto_sync_minutes(d.path(), 30).unwrap();
        assert_eq!(auto_sync_minutes(d.path()), 30);
        set_auto_sync_minutes(d.path(), 0).unwrap();
        assert_eq!(auto_sync_minutes(d.path()), 0);
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(d.path().join("config.json")).unwrap()).unwrap();
        assert_eq!((v["device_id"].as_str(), v["sync_folder"].as_str()), (Some("abc"), Some("/x")));
    }

    #[test]
    fn taken_port_is_noticed() {
        let l = TcpListener::bind("0.0.0.0:0").unwrap();
        assert!(port_taken_locally(l.local_addr().unwrap().port()));
    }

    #[test]
    fn service_answers_and_remembers_peers() {
        let profile = Profile::new("Ann");
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let a = node(da.path(), "A", &profile);
        let b = node(db.path(), "B", &profile);
        a.ledger().append(&Event::new("A", EventKind::FavorSpent { amount: 1, reason: "x".into() })).unwrap();
        let svc = Service::start(a.clone(), 0, |_| {}).unwrap();
        let addr: SocketAddr = format!("127.0.0.1:{}", svc.port).parse().unwrap();
        let o = sync_with(&b, addr).unwrap();
        assert_eq!((o.received, o.peer.device_name.as_str()), (1, "A-pc"));
        assert_eq!(Peers::load(db.path()).devices["A"].addr, addr.to_string());

        // Another profile's device is turned away.
        let stranger = node(tempfile::tempdir().unwrap().path(), "S", &Profile::new("Bob"));
        assert!(sync_with(&stranger, addr).is_err());
        svc.stop();
    }
}
