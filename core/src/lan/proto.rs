//! The sync conversation over an open [`Channel`]. Both sides end up with the union of their
//! events; nothing is ever deleted or overwritten, so the order of syncs never matters.
//!
//! 1. Both send a summary: for each device that created events, how many and a digest of
//!    their ids. Devices with equal summaries are already in step and are skipped.
//! 2. For the devices that differ, both send the ids they hold.
//! 3. Both send the events the other side lacks, as the original JSON lines (so event kinds
//!    from a newer app version pass through an older one untouched).
//!
//! The initiator always speaks first and the two sides take turns, so neither blocks the other.

use super::wire::Channel;
use crate::ledger::{Ledger, Record};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::io;

pub const PROTOCOL: u32 = 1;

/// Who is on the other end. Sent inside the encrypted channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    pub device_id: String,
    pub device_name: String,
    pub profile_id: String,
    #[serde(default)]
    pub protocol: u32,
    /// App version, e.g. "0.4.2", for messages like "update the other device".
    #[serde(default)]
    pub app: String,
}

#[derive(Serialize, Deserialize)]
struct Summary {
    hello: Hello,
    /// device id → (event count, digest of the sorted ids)
    devices: BTreeMap<String, (usize, String)>,
}

#[derive(Serialize, Deserialize)]
struct Ids {
    ids: BTreeMap<String, Vec<String>>,
}

#[derive(Serialize, Deserialize)]
struct Lines {
    lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub peer: Hello,
    /// Events that were new here.
    pub received: usize,
    /// Events sent to the other device.
    pub sent: usize,
}

fn by_device(records: &[Record]) -> BTreeMap<String, Vec<&Record>> {
    let mut map: BTreeMap<String, Vec<&Record>> = BTreeMap::new();
    for r in records {
        map.entry(r.device.clone()).or_default().push(r);
    }
    map
}

fn summarise(groups: &BTreeMap<String, Vec<&Record>>) -> BTreeMap<String, (usize, String)> {
    groups
        .iter()
        .map(|(dev, recs)| {
            let ids: BTreeSet<&str> = recs.iter().map(|r| r.id.as_str()).collect();
            let mut h = Sha256::new();
            for id in &ids {
                h.update(id.as_bytes());
                h.update(b"\n");
            }
            (dev.clone(), (ids.len(), crate::profile::hex(&h.finalize()[..16])))
        })
        .collect()
}

/// Runs one sync over `ch`. `me` must carry this profile's id; a peer with another profile id
/// is refused (it could not have passed the handshake anyway).
pub fn session(ch: &mut Channel, ledger: &Ledger, me: &Hello, initiator: bool) -> io::Result<Outcome> {
    let records = ledger.records()?;
    let groups = by_device(&records);
    let mine = Summary { hello: me.clone(), devices: summarise(&groups) };

    // 1. summaries
    let theirs: Summary = if initiator {
        ch.send_json(&mine)?;
        ch.recv_json()?
    } else {
        let t = ch.recv_json()?;
        ch.send_json(&mine)?;
        t
    };
    if theirs.hello.profile_id != me.profile_id {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "the other device belongs to another profile"));
    }
    let differ: BTreeSet<String> = mine
        .devices
        .keys()
        .chain(theirs.devices.keys())
        .filter(|d| mine.devices.get(*d) != theirs.devices.get(*d))
        .cloned()
        .collect();

    // 2. ids for the devices that differ
    let my_ids = Ids {
        ids: differ
            .iter()
            .filter_map(|d| groups.get(d).map(|recs| (d.clone(), recs.iter().map(|r| r.id.clone()).collect())))
            .collect(),
    };
    let their_ids: Ids = if initiator {
        ch.send_json(&my_ids)?;
        ch.recv_json()?
    } else {
        let t = ch.recv_json()?;
        ch.send_json(&my_ids)?;
        t
    };
    let they_have: HashSet<&str> = their_ids.ids.values().flatten().map(String::as_str).collect();
    let to_send = Lines {
        lines: differ
            .iter()
            .filter_map(|d| groups.get(d))
            .flatten()
            .filter(|r| !they_have.contains(r.id.as_str()))
            .map(|r| r.line.clone())
            .collect(),
    };

    // 3. the missing events
    let got: Lines = if initiator {
        ch.send_json(&to_send)?;
        ch.recv_json()?
    } else {
        let t = ch.recv_json()?;
        ch.send_json(&to_send)?;
        t
    };
    let incoming: Vec<Record> = got.lines.iter().filter_map(|l| Record::parse(l)).collect();
    let received = ledger.add_records(&incoming)?;
    Ok(Outcome { peer: theirs.hello, received, sent: to_send.lines.len() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::{balance, Event, EventKind};
    use std::net::{TcpListener, TcpStream};

    fn hello(dev: &str) -> Hello {
        Hello { device_id: dev.into(), device_name: dev.into(), profile_id: "P".into(), protocol: PROTOCOL, app: String::new() }
    }

    fn done(dev: &str, favor: i64) -> Event {
        Event::new(dev, EventKind::TaskDone { title: "t".into(), grade: "easy".into(), favor, source: None, buffs: vec![] })
    }

    fn run(a: &Ledger, b: &Ledger) -> (Outcome, Outcome) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let b_path = b.path.clone();
        let t = std::thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            let mut ch = Channel::handshake(s, &[3; 32], b"p", false).unwrap();
            session(&mut ch, &Ledger::new(b_path), &hello("B"), false).unwrap()
        });
        let mut ch = Channel::handshake(TcpStream::connect(addr).unwrap(), &[3; 32], b"p", true).unwrap();
        let oa = session(&mut ch, a, &hello("A"), true).unwrap();
        (oa, t.join().unwrap())
    }

    #[test]
    fn converge_both_ways_then_nothing_to_do() {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let a = Ledger::new(da.path().join("events.jsonl"));
        let b = Ledger::new(db.path().join("events.jsonl"));
        a.append(&done("A", 10)).unwrap();
        a.append(&done("A", 20)).unwrap();
        b.append(&done("B", 5)).unwrap();
        // An event kind this version does not know, from a third device.
        let future = Record::parse(r#"{"id":"f1","device":"C","at_ms":1,"type":"timer_started","task":"x"}"#).unwrap();
        b.add_records(std::slice::from_ref(&future)).unwrap();

        let (oa, ob) = run(&a, &b);
        assert_eq!((oa.received, oa.sent, ob.received, ob.sent), (2, 2, 2, 2));
        assert_eq!(oa.peer.device_id, "B");
        assert_eq!(a.records().unwrap(), b.records().unwrap());
        assert_eq!(balance(&a.events().unwrap()).favor, 35);
        assert!(a.records().unwrap().iter().any(|r| r.line == future.line));

        let (oa, ob) = run(&a, &b);
        assert_eq!((oa.received, oa.sent, ob.received, ob.sent), (0, 0, 0, 0));
    }

    #[test]
    fn other_profile_is_refused() {
        let (da, db) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let a = Ledger::new(da.path().join("e.jsonl"));
        let b_path = db.path().join("e.jsonl");
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            let mut ch = Channel::handshake(s, &[3; 32], b"p", false).unwrap();
            let mut h = hello("B");
            h.profile_id = "Q".into();
            session(&mut ch, &Ledger::new(b_path), &h, false)
        });
        let mut ch = Channel::handshake(TcpStream::connect(addr).unwrap(), &[3; 32], b"p", true).unwrap();
        assert!(session(&mut ch, &a, &hello("A"), true).is_err());
        let _ = t.join();
    }
}
