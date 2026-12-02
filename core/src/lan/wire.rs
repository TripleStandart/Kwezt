//! Encrypted, authenticated channel between two Kwezt devices.
//!
//! Every connection opens with one plain line naming what it is for, then a Noise handshake
//! (`Noise_NNpsk0_25519_ChaChaPoly_SHA256`): fresh keys every session (forward secrecy) and a
//! pre-shared key, so only devices that hold the profile key (or, while pairing, the code)
//! get through. After that every message is encrypted and tamper-proof.

use serde::{de::DeserializeOwned, Serialize};
use snow::{Builder, TransportState};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const PARAMS: &str = "Noise_NNpsk0_25519_ChaChaPoly_SHA256";
const MAX_FRAME: usize = 65535;
const TAG_LEN: usize = 16;
/// Largest message accepted (a ledger of several hundred thousand events fits).
const MAX_MESSAGE: usize = 256 * 1024 * 1024;
/// Longest preamble line.
const MAX_LINE: usize = 200;

pub const IO_TIMEOUT: Duration = Duration::from_secs(30);

fn err(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

fn noise(e: snow::Error) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, format!("handshake failed ({e}): the other device has a different profile key or pairing code"))
}

pub fn write_frame(s: &mut TcpStream, data: &[u8]) -> io::Result<()> {
    if data.len() > MAX_FRAME {
        return Err(err("frame too large"));
    }
    let mut buf = Vec::with_capacity(2 + data.len());
    buf.extend_from_slice(&(data.len() as u16).to_be_bytes());
    buf.extend_from_slice(data);
    s.write_all(&buf)
}

pub fn read_frame(s: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut len = [0u8; 2];
    s.read_exact(&mut len)?;
    let mut data = vec![0u8; u16::from_be_bytes(len) as usize];
    s.read_exact(&mut data)?;
    Ok(data)
}

/// Writes the opening line, e.g. `KWEZT1 SYNC 0123abcd`.
pub fn write_preamble(s: &mut TcpStream, words: &[&str]) -> io::Result<()> {
    let line = format!("KWEZT1 {}\n", words.join(" "));
    s.write_all(line.as_bytes())
}

/// Reads the opening line and returns its words after `KWEZT1`.
pub fn read_preamble(s: &mut TcpStream) -> io::Result<Vec<String>> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        s.read_exact(&mut byte)?;
        if byte[0] == b'\n' {
            break;
        }
        line.push(byte[0]);
        if line.len() > MAX_LINE {
            return Err(err("not a Kwezt connection"));
        }
    }
    let text = String::from_utf8(line).map_err(|_| err("not a Kwezt connection"))?;
    let mut words = text.split_whitespace().map(str::to_string);
    if words.next().as_deref() != Some("KWEZT1") {
        return Err(err("not a Kwezt connection (or a newer protocol version)"));
    }
    Ok(words.collect())
}

pub struct Channel {
    stream: TcpStream,
    transport: TransportState,
}

impl Channel {
    /// Runs the handshake. `prologue` must be the same on both sides (it binds the purpose of
    /// the connection into the keys).
    pub fn handshake(mut stream: TcpStream, psk: &[u8; 32], prologue: &[u8], initiator: bool) -> io::Result<Channel> {
        stream.set_read_timeout(Some(IO_TIMEOUT))?;
        stream.set_write_timeout(Some(IO_TIMEOUT))?;
        stream.set_nodelay(true).ok();
        let params = PARAMS.parse().map_err(noise)?;
        let builder = Builder::new(params).psk(0, psk).map_err(noise)?.prologue(prologue).map_err(noise)?;
        let mut hs = if initiator { builder.build_initiator() } else { builder.build_responder() }.map_err(noise)?;
        let mut buf = vec![0u8; MAX_FRAME];
        let mut payload = vec![0u8; MAX_FRAME];
        if initiator {
            let n = hs.write_message(&[], &mut buf).map_err(noise)?;
            write_frame(&mut stream, &buf[..n])?;
            let msg = read_frame(&mut stream)?;
            hs.read_message(&msg, &mut payload).map_err(noise)?;
        } else {
            let msg = read_frame(&mut stream)?;
            hs.read_message(&msg, &mut payload).map_err(noise)?;
            let n = hs.write_message(&[], &mut buf).map_err(noise)?;
            write_frame(&mut stream, &buf[..n])?;
        }
        let transport = hs.into_transport_mode().map_err(noise)?;
        Ok(Channel { stream, transport })
    }

    fn send_frame(&mut self, plain: &[u8]) -> io::Result<()> {
        let mut buf = vec![0u8; plain.len() + TAG_LEN];
        let n = self.transport.write_message(plain, &mut buf).map_err(|e| err(format!("encrypt: {e}")))?;
        write_frame(&mut self.stream, &buf[..n])
    }

    fn recv_frame(&mut self) -> io::Result<Vec<u8>> {
        let msg = read_frame(&mut self.stream)?;
        let mut out = vec![0u8; msg.len()];
        let n = self.transport.read_message(&msg, &mut out).map_err(|_| err("message was changed on the way or keys differ"))?;
        out.truncate(n);
        Ok(out)
    }

    /// Sends one message of any size: its length first, then chunks.
    pub fn send(&mut self, data: &[u8]) -> io::Result<()> {
        if data.len() > MAX_MESSAGE {
            return Err(err("message too large"));
        }
        self.send_frame(&(data.len() as u32).to_be_bytes())?;
        for chunk in data.chunks(MAX_FRAME - TAG_LEN) {
            self.send_frame(chunk)?;
        }
        Ok(())
    }

    pub fn recv(&mut self) -> io::Result<Vec<u8>> {
        let head = self.recv_frame()?;
        let len = u32::from_be_bytes(head.try_into().map_err(|_| err("bad message header"))?) as usize;
        if len > MAX_MESSAGE {
            return Err(err("message too large"));
        }
        let mut data = Vec::with_capacity(len);
        while data.len() < len {
            let chunk = self.recv_frame()?;
            if chunk.is_empty() || data.len() + chunk.len() > len {
                return Err(err("bad message chunk"));
            }
            data.extend_from_slice(&chunk);
        }
        Ok(data)
    }

    pub fn send_json<T: Serialize>(&mut self, value: &T) -> io::Result<()> {
        self.send(&serde_json::to_vec(value).map_err(io::Error::other)?)
    }

    pub fn recv_json<T: DeserializeOwned>(&mut self) -> io::Result<T> {
        serde_json::from_slice(&self.recv()?).map_err(|e| err(format!("unexpected message: {e}")))
    }

    pub fn peer_addr(&self) -> Option<std::net::SocketAddr> {
        self.stream.peer_addr().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn pair(psk_a: [u8; 32], psk_b: [u8; 32]) -> (io::Result<Channel>, io::Result<Channel>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            Channel::handshake(s, &psk_b, b"test", false)
        });
        let a = Channel::handshake(TcpStream::connect(addr).unwrap(), &psk_a, b"test", true);
        (a, t.join().unwrap())
    }

    #[test]
    fn same_key_talks_big_messages() {
        let (a, b) = pair([7; 32], [7; 32]);
        let (mut a, mut b) = (a.unwrap(), b.unwrap());
        let big: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let t = std::thread::spawn(move || {
            let got = b.recv().unwrap();
            b.send(b"ok").unwrap();
            got
        });
        a.send(&big).unwrap();
        assert_eq!(a.recv().unwrap(), b"ok");
        assert_eq!(t.join().unwrap(), big);
    }

    #[test]
    fn different_key_is_refused() {
        let (a, b) = pair([1; 32], [2; 32]);
        assert!(a.is_err() || b.is_err());
    }
}
