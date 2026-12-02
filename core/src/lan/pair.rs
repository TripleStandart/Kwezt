//! Pairing: bringing a new device into a profile with a short code.
//!
//! The device that already has the profile runs `kwezt pair` and shows a code such as
//! `42-381-907`. The first two digits pick the pairing window on the network (so two windows
//! open at once don't mix up); the other six are the secret. The new device types the code
//! (`kwezt join 42-381-907`).
//!
//! The secret is never sent. Both sides run SPAKE2 (a password-authenticated key exchange):
//! they end up with the same strong key only if they typed the same code, and someone
//! listening on the network learns nothing they could guess offline. That key opens a Noise
//! channel, over which the profile is handed over. One wrong attempt closes the window, so the
//! code can't be guessed online either.

use super::proto::{self, Hello, Outcome};
use super::wire::{read_frame, read_preamble, write_frame, write_preamble, Channel};
use crate::ledger::Ledger;
use crate::profile::{derive, Profile};
use serde::{Deserialize, Serialize};
use spake2::{Ed25519Group, Identity, Password, Spake2};
use std::io;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code {
    pub slot: String,
    pub secret: String,
}

impl Code {
    pub fn random() -> Code {
        let mut b = [0u8; 8];
        getrandom::fill(&mut b).expect("system random generator");
        let n = u64::from_le_bytes(b);
        Code { slot: format!("{:02}", 10 + n % 90), secret: format!("{:06}", (n / 90) % 1_000_000) }
    }

    /// Accepts `42-381-907`, `42381907`, `42 381 907`.
    pub fn parse(text: &str) -> Option<Code> {
        let digits: String = text.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
        if digits.len() != 8 || !digits.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        Some(Code { slot: digits[..2].to_string(), secret: digits[2..].to_string() })
    }

    pub fn display(&self) -> String {
        format!("{}-{}-{}", self.slot, &self.secret[..3], &self.secret[3..])
    }
}

/// What the joining device learns.
#[derive(Serialize, Deserialize)]
struct Invite {
    profile: Profile,
}

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, msg.to_string())
}

/// SPAKE2 over plain frames, then a Noise channel keyed by its result.
fn open(mut stream: TcpStream, code: &Code, initiator: bool) -> io::Result<Channel> {
    stream.set_read_timeout(Some(super::wire::IO_TIMEOUT))?;
    let password = Password::new(format!("{}{}", code.slot, code.secret).as_bytes());
    let (state, msg) = Spake2::<Ed25519Group>::start_symmetric(&password, &Identity::new(b"kwezt-pair-v1"));
    let theirs = if initiator {
        write_frame(&mut stream, &msg)?;
        read_frame(&mut stream)?
    } else {
        let t = read_frame(&mut stream)?;
        write_frame(&mut stream, &msg)?;
        t
    };
    let key = state.finish(&theirs).map_err(|_| bad("pairing failed: bad message from the other device"))?;
    let psk = derive(&key, b"kwezt-pair-psk-v1");
    Channel::handshake(stream, &psk, format!("kwezt-pair {}", code.slot).as_bytes(), initiator)
        .map_err(|_| bad("pairing failed: the code does not match. Start pairing again for a new code"))
}

/// The pairing window on the device that has the profile. Bind it, show the code, then call
/// [`PairingWindow::wait`].
pub struct PairingWindow {
    pub code: Code,
    listener: TcpListener,
}

impl PairingWindow {
    pub fn open(code: Code) -> io::Result<PairingWindow> {
        Ok(PairingWindow { code, listener: TcpListener::bind("0.0.0.0:0")? })
    }

    pub fn port(&self) -> u16 {
        self.listener.local_addr().map(|a| a.port()).unwrap_or(0)
    }

    /// Waits up to `timeout` for one device to join. On success the new device holds the
    /// profile, and both ledgers have been synced once. Connections that are not pairing
    /// attempts for this window are ignored; a wrong code ends the window.
    pub fn wait(self, timeout: Duration, profile: &Profile, ledger: &Ledger, me: &Hello) -> io::Result<Outcome> {
        let end = Instant::now() + timeout;
        self.listener.set_nonblocking(true)?;
        loop {
            if Instant::now() >= end {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "no device joined in time"));
            }
            let stream = match self.listener.accept() {
                Ok((s, _)) => s,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
                Err(e) => return Err(e),
            };
            stream.set_nonblocking(false)?;
            let mut s = stream;
            s.set_read_timeout(Some(Duration::from_secs(10)))?;
            match read_preamble(&mut s) {
                Ok(words) if words.len() == 2 && words[0] == "PAIR" && words[1] == self.code.slot => {}
                _ => continue,
            }
            let mut ch = open(s, &self.code, false)?;
            ch.send_json(&Invite { profile: profile.clone() })?;
            return proto::session(&mut ch, ledger, me, false);
        }
    }
}

/// Joins a profile from the new device. `addr` is the pairing device; find it with
/// [`find_window`] or ask the person for the address shown by `kwezt pair`. Returns the
/// profile (the caller saves it) and the first sync's result.
pub fn join(addr: SocketAddr, code: &Code, ledger: &Ledger, me: &Hello) -> io::Result<(Profile, Outcome)> {
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(5))?;
    write_preamble(&mut s, &["PAIR", &code.slot])?;
    let mut ch = open(s, code, true)?;
    let invite: Invite = ch.recv_json()?;
    invite.profile.key_bytes()?;
    let mut me = me.clone();
    me.profile_id = invite.profile.id.clone();
    let outcome = proto::session(&mut ch, ledger, &me, true)?;
    Ok((invite.profile, outcome))
}

/// Looks on the network for a pairing window with this code's slot.
pub fn find_window(daemon: &mdns_sd::ServiceDaemon, code: &Code, wait: Duration) -> io::Result<Option<SocketAddr>> {
    let found = super::discovery::scan(daemon, wait, |f| f.pairing_slot.as_deref() == Some(code.slot.as_str()))?;
    Ok(found.into_iter().find(|f| f.pairing_slot.as_deref() == Some(code.slot.as_str())).and_then(|f| f.addrs.first().copied()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::{Event, EventKind};

    fn hello(dev: &str, profile: &str) -> Hello {
        Hello { device_id: dev.into(), device_name: dev.into(), profile_id: profile.into(), protocol: proto::PROTOCOL, app: String::new() }
    }

    #[test]
    fn codes() {
        let c = Code::random();
        assert_eq!(Code::parse(&c.display()), Some(c.clone()));
        assert!(c.slot.parse::<u32>().unwrap() >= 10);
        assert_eq!(Code::parse("42 381 907").unwrap().display(), "42-381-907");
        assert!(Code::parse("42-381-90").is_none());
        assert!(Code::parse("42-381-90x").is_none());
    }

    fn attempt(typed: &str) -> (io::Result<Outcome>, io::Result<(Profile, Outcome)>, Ledger, Ledger, Profile) {
        let (da, db) = (tempfile::tempdir().unwrap().keep(), tempfile::tempdir().unwrap().keep());
        let profile = Profile::new("Ann");
        let a = Ledger::new(da.join("events.jsonl"));
        let b = Ledger::new(db.join("events.jsonl"));
        a.append(&Event::new("A", EventKind::FavorSpent { amount: 1, reason: "tea".into() })).unwrap();
        b.append(&Event::new("B", EventKind::FavorSpent { amount: 2, reason: "cake".into() })).unwrap();
        let window = PairingWindow::open(Code::parse("42-381-907").unwrap()).unwrap();
        let addr: SocketAddr = format!("127.0.0.1:{}", window.port()).parse().unwrap();
        let (p2, a_path) = (profile.clone(), a.path.clone());
        let t = std::thread::spawn(move || window.wait(Duration::from_secs(10), &p2, &Ledger::new(a_path), &hello("A", &p2.id)));
        let joined = join(addr, &Code::parse(typed).unwrap(), &b, &hello("B", "old-profile"));
        (t.join().unwrap(), joined, a, b, profile)
    }

    #[test]
    fn right_code_hands_over_profile_and_syncs() {
        let (pairer, joiner, a, b, profile) = attempt("42381907");
        let (got, out_b) = joiner.unwrap();
        assert_eq!(got, profile);
        assert_eq!(out_b.received, 1);
        assert_eq!(pairer.unwrap().received, 1);
        assert_eq!(a.records().unwrap(), b.records().unwrap());
    }

    #[test]
    fn wrong_code_gets_nothing() {
        let (pairer, joiner, _a, b, _) = attempt("42381908");
        assert!(pairer.is_err());
        assert!(joiner.is_err());
        assert_eq!(b.records().unwrap().len(), 1);
    }
}
