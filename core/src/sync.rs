//! Folder sync (WebDAV, Nextcloud, Syncthing, Dropbox, a USB stick: anything that syncs a folder).
//!
//! Layout inside the chosen folder:
//! `kwezt-sync/events/<device-id>.jsonl` — each device writes ONLY its own file, so two devices
//! never write the same file and sync tools never see a conflict. Merging is a union by event
//! id, so syncing twice, or in any order, gives the same result.

use crate::ledger::{read_records, write_records, Ledger, Record};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const SYNC_DIR: &str = "kwezt-sync";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SyncReport {
    /// Events that were new to this device.
    pub received: usize,
    /// This device's events now in the shared folder.
    pub published: usize,
    /// Other devices whose files were read.
    pub peers: usize,
    /// Lines skipped because they could not be read (e.g. a file mid-sync).
    pub skipped_lines: usize,
}

pub fn events_dir(folder: &Path) -> PathBuf {
    folder.join(SYNC_DIR).join("events")
}

pub fn sync(ledger: &Ledger, device_id: &str, folder: &Path) -> io::Result<SyncReport> {
    if !folder.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("sync folder {} does not exist", folder.display())));
    }
    let dir = events_dir(folder);
    fs::create_dir_all(&dir)?;

    let mut incoming: Vec<Record> = Vec::new();
    let mut report = SyncReport::default();
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let (records, bad) = read_records(&path)?;
        report.skipped_lines += bad;
        if path.file_stem().and_then(|s| s.to_str()) != Some(device_id) {
            report.peers += 1;
        }
        incoming.extend(records);
    }

    // Records, not typed events: kinds from a newer app version pass through untouched.
    report.received = ledger.add_records(&incoming)?;

    let mine: Vec<Record> = ledger.records()?.into_iter().filter(|r| r.device == device_id).collect();
    report.published = mine.len();
    write_records(&dir.join(format!("{device_id}.jsonl")), &mine)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::{balance, Event, EventKind};

    fn done(device: &str, favor: i64) -> Event {
        Event::new(device, EventKind::TaskDone { title: "t".into(), grade: "easy".into(), favor, source: None, buffs: vec![] })
    }

    #[test]
    fn two_devices_converge() {
        let shared = tempfile::tempdir().unwrap();
        let a_dir = tempfile::tempdir().unwrap();
        let b_dir = tempfile::tempdir().unwrap();
        let a = Ledger::new(a_dir.path().join("events.jsonl"));
        let b = Ledger::new(b_dir.path().join("events.jsonl"));
        a.append(&done("A", 10)).unwrap();
        a.append(&done("A", 20)).unwrap();
        b.append(&done("B", 5)).unwrap();

        sync(&a, "A", shared.path()).unwrap();
        let rb = sync(&b, "B", shared.path()).unwrap();
        assert_eq!(rb.received, 2);
        let ra = sync(&a, "A", shared.path()).unwrap();
        assert_eq!(ra.received, 1);

        let (ea, eb) = (a.events().unwrap(), b.events().unwrap());
        assert_eq!(ea, eb);
        assert_eq!(balance(&ea).favor, 35);

        // Syncing again changes nothing.
        let again = sync(&a, "A", shared.path()).unwrap();
        assert_eq!(again.received, 0);
        assert_eq!(a.events().unwrap().len(), 3);
    }

    #[test]
    fn damaged_line_is_skipped_not_fatal() {
        let shared = tempfile::tempdir().unwrap();
        let dir = events_dir(shared.path());
        fs::create_dir_all(&dir).unwrap();
        let good = serde_json::to_string(&done("C", 7)).unwrap();
        fs::write(dir.join("C.jsonl"), format!("{good}\n{{\"id\":\"half")).unwrap();
        let local = tempfile::tempdir().unwrap();
        let l = Ledger::new(local.path().join("events.jsonl"));
        let r = sync(&l, "A", shared.path()).unwrap();
        assert_eq!((r.received, r.skipped_lines), (1, 1));
    }
}
