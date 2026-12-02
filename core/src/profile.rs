//! Profiles: who the data belongs to.
//!
//! A profile is one person's Kwezt: their ledger, shared by all their devices. It is a random
//! 256-bit key plus a readable name. Devices that hold the same key are the same person's and
//! sync with each other; a device without it cannot even finish a handshake. The key never
//! leaves a device except through pairing (`kwezt pair` / `kwezt join`), and it is never put in
//! the sync folder.
//!
//! Several people on one network each have their own profile, so their devices find each other
//! but never mix data. Several people on one computer each use their own OS account (own data
//! folder) or `KWEZT_DATA_DIR`.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io;
use std::path::Path;

pub const FILE: &str = "profile.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Stable id, shown to tell profiles apart. Not secret.
    pub id: String,
    /// The person's name, e.g. "Claudius". Shown on other devices when pairing.
    pub name: String,
    /// The profile key, 64 hex characters. Secret: whoever has it can read and add events.
    pub key: String,
}

impl Profile {
    pub fn new(name: &str) -> Profile {
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).expect("system random generator");
        Profile { id: uuid::Uuid::new_v4().to_string(), name: name.to_string(), key: hex(&key) }
    }

    pub fn key_bytes(&self) -> io::Result<[u8; 32]> {
        let bytes = unhex(&self.key).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "profile key is damaged"))?;
        bytes.try_into().map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "profile key has the wrong length"))
    }

    /// Short public tag announced on the network so devices of the same profile recognise each
    /// other without revealing the key or the name. Same key → same tag.
    pub fn tag(&self) -> io::Result<String> {
        Ok(hex(&derive(&self.key_bytes()?, b"kwezt-tag-v1")[..8]))
    }

    /// The pre-shared key for encrypted sync sessions between this profile's devices.
    pub fn sync_psk(&self) -> io::Result<[u8; 32]> {
        Ok(derive(&self.key_bytes()?, b"kwezt-sync-v1"))
    }

    /// Reads `profile.json` from the data folder; `None` if there is none yet.
    pub fn load(dir: &Path) -> io::Result<Option<Profile>> {
        match std::fs::read_to_string(dir.join(FILE)) {
            Ok(text) => serde_json::from_str(&text).map(Some).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{FILE} is damaged: {e}"))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Loads the profile, creating a new one on first run.
    pub fn load_or_create(dir: &Path, default_name: &str) -> io::Result<Profile> {
        if let Some(p) = Profile::load(dir)? {
            return Ok(p);
        }
        let p = Profile::new(default_name);
        p.save(dir)?;
        Ok(p)
    }

    /// Saves atomically, readable by this OS user only (it holds the key).
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(FILE);
        let tmp = dir.join(format!("{FILE}.tmp"));
        std::fs::write(&tmp, serde_json::to_string_pretty(self).map_err(io::Error::other)?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
        }
        std::fs::rename(tmp, path)
    }
}

/// The OS user name, used as the name of a new profile.
pub fn default_name() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .ok()
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "Me".to_string())
}

pub fn derive(key: &[u8], label: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(label);
    h.update([0u8]);
    h.update(key);
    h.finalize().into()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_profiles_differ_and_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let a = Profile::load_or_create(dir.path(), "Ann").unwrap();
        let again = Profile::load_or_create(dir.path(), "ignored").unwrap();
        assert_eq!(a, again);
        let b = Profile::new("Ann");
        assert_ne!(a.key, b.key);
        assert_ne!(a.tag().unwrap(), b.tag().unwrap());
        assert_eq!(a.tag().unwrap().len(), 16);
        assert_ne!(a.sync_psk().unwrap(), a.key_bytes().unwrap());
    }

    #[test]
    fn hex_round_trip() {
        assert_eq!(unhex(&hex(&[0, 1, 254, 255])).unwrap(), vec![0, 1, 254, 255]);
        assert!(unhex("abc").is_none());
        assert!(unhex("zz").is_none());
    }
}
