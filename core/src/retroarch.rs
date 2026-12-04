//! RetroArch through its Network Control Interface (plain UDP, default port 55355).
//!
//! Commands used, all present in RetroArch 1.18 (the Linux Mint 22 version) and later:
//! `VERSION`, `GET_STATUS`, `SHOW_MSG <text>`, `PAUSE_TOGGLE`,
//! `READ_CORE_MEMORY <hex addr> <n>`, `WRITE_CORE_MEMORY <hex addr> <hex bytes...>`.
//! Commands without a reply (SHOW_MSG, PAUSE_TOGGLE) are fire-and-forget.
//!
//! Safety (project rule: never touch online games): before anything that changes a game
//! (pause, memory writes) callers check [`Safety`]: RetroAchievements hardcore mode (a memory
//! write would silently turn it off) and an active netplay session both block it.

use std::fs;
use std::io;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 55355;
pub const DEFAULT_NETPLAY_PORT: u16 = 55435;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// RetroArch answered but no game is loaded.
    NoGame,
    Running {
        paused: bool,
        /// Core or system name, e.g. `Nestopia` or `mGBA`.
        system: String,
        /// File name without extension, e.g. `Super Mario Land (World)`.
        game: String,
        /// CRC32 of the content in lower-case hex, when RetroArch reports it.
        crc32: Option<String>,
    },
}

/// Parses a `GET_STATUS` reply.
/// Examples: `GET_STATUS PLAYING mGBA,kwezttest,crc32=188ea833` and `GET_STATUS CONTENTLESS`.
pub fn parse_status(reply: &str) -> Option<Status> {
    let rest = reply.trim().strip_prefix("GET_STATUS ")?;
    if rest.starts_with("CONTENTLESS") {
        return Some(Status::NoGame);
    }
    let (state, info) = rest.split_once(' ').unwrap_or((rest, ""));
    let paused = match state {
        "PAUSED" => true,
        "PLAYING" => false,
        _ => return None,
    };
    // The game name may itself contain commas, so take the system from the front and the
    // optional crc32 from the back.
    let (system, tail) = info.split_once(',').unwrap_or((info, ""));
    let (game, crc32) = match tail.rsplit_once(",crc32=") {
        Some((g, c)) => (g, Some(c.trim().to_ascii_lowercase())),
        None => match tail.strip_prefix("crc32=") {
            Some(c) => ("", Some(c.trim().to_ascii_lowercase())),
            None => (tail, None),
        },
    };
    Some(Status::Running { paused, system: system.to_string(), game: game.to_string(), crc32 })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemoryError {
    /// The core publishes no memory map (e.g. Nestopia). Try another core for that system.
    NoMemoryMap,
    /// The address is outside every memory region the core publishes.
    NoDescriptor,
    ReadOnly,
    Other(String),
}

impl std::fmt::Display for MemoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MemoryError::NoMemoryMap => write!(f, "this emulator core does not allow memory changes; try another core for this system"),
            MemoryError::NoDescriptor => write!(f, "that address is not in the game's memory"),
            MemoryError::ReadOnly => write!(f, "that address is read-only"),
            MemoryError::Other(s) => write!(f, "{s}"),
        }
    }
}

fn memory_error(reason: &str) -> MemoryError {
    let r = reason.trim();
    if r.contains("no memory map") {
        MemoryError::NoMemoryMap
    } else if r.contains("no descriptor") || r.contains("no data") {
        MemoryError::NoDescriptor
    } else if r.contains("readonly") || r.contains("read-only") {
        MemoryError::ReadOnly
    } else {
        MemoryError::Other(r.to_string())
    }
}

/// Parses `READ_CORE_MEMORY c000 29 00` (bytes) or `READ_CORE_MEMORY c000 -1 <why>`.
pub fn parse_read_reply(reply: &str) -> Result<Vec<u8>, MemoryError> {
    let rest = reply.trim().strip_prefix("READ_CORE_MEMORY ").ok_or_else(|| MemoryError::Other(format!("unexpected reply: {reply}")))?;
    let mut parts = rest.split_whitespace();
    parts.next(); // address
    let words: Vec<&str> = parts.collect();
    if words.first() == Some(&"-1") {
        return Err(memory_error(&words[1..].join(" ")));
    }
    words
        .iter()
        .map(|w| u8::from_str_radix(w, 16).map_err(|_| MemoryError::Other(format!("unexpected reply: {reply}"))))
        .collect()
}

/// Parses `WRITE_CORE_MEMORY c010 2` (bytes written) or `WRITE_CORE_MEMORY c010 -1 <why>`.
pub fn parse_write_reply(reply: &str) -> Result<usize, MemoryError> {
    let rest = reply.trim().strip_prefix("WRITE_CORE_MEMORY ").ok_or_else(|| MemoryError::Other(format!("unexpected reply: {reply}")))?;
    let words: Vec<&str> = rest.split_whitespace().skip(1).collect();
    match words.first() {
        Some(&"-1") => Err(memory_error(&words[1..].join(" "))),
        Some(n) => n.parse().map_err(|_| MemoryError::Other(format!("unexpected reply: {reply}"))),
        None => Err(MemoryError::Other(format!("unexpected reply: {reply}"))),
    }
}

/// Banner text must be one line; RetroArch shows it on screen for a few seconds.
pub fn banner_text(text: &str) -> String {
    let one_line: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    one_line.chars().take(200).collect()
}

pub struct RetroArch {
    addr: SocketAddr,
    timeout: Duration,
}

impl RetroArch {
    pub fn new(host: &str, port: u16) -> io::Result<Self> {
        let addr = (host, port)
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("cannot resolve {host}")))?;
        Ok(RetroArch { addr, timeout: Duration::from_millis(700) })
    }

    pub fn local() -> Self {
        RetroArch { addr: SocketAddr::from(([127, 0, 0, 1], DEFAULT_PORT)), timeout: Duration::from_millis(700) }
    }

    pub fn with_timeout(mut self, t: Duration) -> Self {
        self.timeout = t;
        self
    }

    fn socket(&self) -> io::Result<UdpSocket> {
        let bind: SocketAddr = if self.addr.is_ipv4() { ([0, 0, 0, 0], 0).into() } else { "[::]:0".parse().unwrap() };
        let s = UdpSocket::bind(bind)?;
        s.set_read_timeout(Some(self.timeout))?;
        Ok(s)
    }

    /// Sends a command that has no reply.
    pub fn send(&self, cmd: &str) -> io::Result<()> {
        self.socket()?.send_to(cmd.as_bytes(), self.addr).map(|_| ())
    }

    /// Sends a command and waits for its one-datagram reply. A timeout means RetroArch is not
    /// running, or its network commands are off.
    pub fn ask(&self, cmd: &str) -> io::Result<String> {
        let s = self.socket()?;
        s.send_to(cmd.as_bytes(), self.addr)?;
        // Memory reads answer with up to ~12 KB of text; Windows refuses a smaller buffer (error 10040).
        let mut buf = vec![0u8; 65536];
        let (n, _) = s.recv_from(&mut buf).map_err(|e| match e.kind() {
            // Windows reports "nothing listens on that port" (ICMP port unreachable) as
            // ConnectionReset (error 10054): same meaning as no answer.
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::ConnectionReset => io::Error::new(
                io::ErrorKind::TimedOut,
                "RetroArch did not answer: is it running, with Settings > Network > Network Commands on?",
            ),
            _ => e,
        })?;
        Ok(String::from_utf8_lossy(&buf[..n]).trim_end().to_string())
    }

    pub fn version(&self) -> io::Result<String> {
        self.ask("VERSION")
    }

    pub fn status(&self) -> io::Result<Status> {
        let r = self.ask("GET_STATUS")?;
        parse_status(&r).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, format!("unexpected reply: {r}")))
    }

    pub fn show_message(&self, text: &str) -> io::Result<()> {
        self.send(&format!("SHOW_MSG {}", banner_text(text)))
    }

    /// Pauses or resumes. Reads the state first because RetroArch only offers a toggle.
    pub fn set_paused(&self, paused: bool) -> io::Result<bool> {
        match self.status()? {
            Status::Running { paused: now, .. } if now != paused => {
                self.send("PAUSE_TOGGLE")?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    pub fn read_memory(&self, address: u32, len: usize) -> io::Result<Result<Vec<u8>, MemoryError>> {
        Ok(parse_read_reply(&self.ask(&format!("READ_CORE_MEMORY {address:x} {len}"))?))
    }

    pub fn write_memory(&self, address: u32, bytes: &[u8]) -> io::Result<Result<usize, MemoryError>> {
        let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
        Ok(parse_write_reply(&self.ask(&format!("WRITE_CORE_MEMORY {address:x} {}", hex.join(" ")))?))
    }
}

// ---------------------------------------------------------------------------------------------
// retroarch.cfg: finding it, reading it, turning network commands on.

/// Where RetroArch keeps its settings on Linux: normal install, Flatpak, Snap.
pub fn config_candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    // Set by tests, or by people with RetroArch in an unusual place (e.g. a portable copy).
    if let Some(p) = std::env::var_os("KWEZT_RETROARCH_CFG") {
        v.push(PathBuf::from(p));
    }
    if let Some(c) = dirs::config_dir() {
        v.push(c.join("retroarch/retroarch.cfg"));
    }
    if let Some(h) = dirs::home_dir() {
        v.push(h.join(".var/app/org.libretro.RetroArch/config/retroarch/retroarch.cfg"));
        v.push(h.join("snap/retroarch/current/.config/retroarch/retroarch.cfg"));
        v.push(h.join(".config/retroarch/retroarch.cfg"));
    }
    if let Some(a) = std::env::var_os("APPDATA") {
        v.push(PathBuf::from(a).join("RetroArch/retroarch.cfg"));
    }
    // Windows: the installer's default folder, Scoop, and the Steam version.
    if cfg!(windows) {
        v.push(PathBuf::from(r"C:\RetroArch-Win64\retroarch.cfg"));
        if let Some(h) = dirs::home_dir() {
            v.push(h.join(r"scoop\apps\retroarch\current\retroarch.cfg"));
        }
        v.push(PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\RetroArch\retroarch.cfg"));
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|p| seen.insert(p.clone()));
    v
}

pub fn find_configs() -> Vec<PathBuf> {
    config_candidates().into_iter().filter(|p| p.is_file()).collect()
}

/// Reads `key = "value"` from retroarch.cfg text.
pub fn cfg_get(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == key).then(|| v.trim().trim_matches('"').to_string())
    })
}

/// Sets `key = "value"`, replacing an existing line or appending one.
pub fn cfg_set(text: &str, key: &str, value: &str) -> String {
    let line = format!("{key} = \"{value}\"");
    let mut found = false;
    let mut out: Vec<String> = text
        .lines()
        .map(|l| match l.split_once('=') {
            Some((k, _)) if k.trim() == key => {
                found = true;
                line.clone()
            }
            _ => l.to_string(),
        })
        .collect();
    if !found {
        out.push(line);
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// What the RetroArch settings say, as far as Kwezt cares.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CfgInfo {
    pub network_commands: bool,
    pub port: u16,
    pub hardcore: bool,
    pub netplay_port: u16,
}

pub fn cfg_info(text: &str) -> CfgInfo {
    let yes = |k: &str| cfg_get(text, k).as_deref() == Some("true");
    CfgInfo {
        network_commands: yes("network_cmd_enable"),
        port: cfg_get(text, "network_cmd_port").and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_PORT),
        hardcore: yes("cheevos_enable") && yes("cheevos_hardcore_mode_enable"),
        netplay_port: cfg_get(text, "netplay_ip_port").and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_NETPLAY_PORT),
    }
}

/// Turns network commands on in a retroarch.cfg file (keeps a `.kwezt-backup` copy first).
/// Returns false if they were already on.
pub fn enable_network_commands(path: &Path) -> io::Result<bool> {
    let text = fs::read_to_string(path)?;
    if cfg_info(&text).network_commands {
        return Ok(false);
    }
    let backup = path.with_extension("cfg.kwezt-backup");
    if !backup.exists() {
        fs::copy(path, &backup)?;
    }
    let mut new = cfg_set(&text, "network_cmd_enable", "true");
    if cfg_get(&new, "network_cmd_port").is_none() {
        new = cfg_set(&new, "network_cmd_port", &DEFAULT_PORT.to_string());
    }
    fs::write(path, new)?;
    Ok(true)
}

/// Is a RetroArch process running? (Linux: looks through /proc. Elsewhere: unknown = false.)
pub fn retroarch_running() -> bool {
    if cfg!(windows) {
        return std::process::Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq retroarch.exe", "/NH"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("retroarch.exe"))
            .unwrap_or(false);
    }
    let Ok(dir) = fs::read_dir("/proc") else { return false };
    dir.flatten().any(|e| {
        fs::read(e.path().join("cmdline"))
            .map(|c| {
                let first = c.split(|b| *b == 0).next().unwrap_or(&[]);
                let name = String::from_utf8_lossy(first).to_ascii_lowercase();
                name.rsplit('/').next().unwrap_or("").starts_with("retroarch")
            })
            .unwrap_or(false)
    })
}

// ---------------------------------------------------------------------------------------------
// Safety: never touch online play.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// RetroAchievements hardcore mode is on: memory changes would switch it off, and its
    /// leaderboards are online play.
    Hardcore,
    /// A netplay session (online multiplayer) seems active.
    Netplay,
}

impl std::fmt::Display for Block {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Block::Hardcore => write!(f, "RetroAchievements hardcore mode is on, and Kwezt never touches online play"),
            Block::Netplay => write!(f, "a netplay (online) session is running, and Kwezt never touches online play"),
        }
    }
}

/// Linux: is any TCP socket using the netplay port? Reads /proc/net/tcp and tcp6.
/// Windows: reads `netstat -an -p TCP` (and TCPv6). If the check cannot run, Kwezt assumes
/// netplay may be on, so it blocks rather than risk touching online play.
pub fn netplay_socket_open(port: u16) -> bool {
    if cfg!(windows) {
        let mut any_ok = false;
        for proto in ["TCP", "TCPv6"] {
            if let Ok(o) = std::process::Command::new("netstat").args(["-an", "-p", proto]).output() {
                if o.status.success() {
                    any_ok = true;
                    if netstat_has_port(&String::from_utf8_lossy(&o.stdout), port) {
                        return true;
                    }
                }
            }
        }
        return !any_ok;
    }
    if !Path::new("/proc/net/tcp").exists() {
        return true; // unknown system: be safe
    }
    ["/proc/net/tcp", "/proc/net/tcp6"].iter().any(|p| fs::read_to_string(p).map(|t| proc_net_has_port(&t, port)).unwrap_or(false))
}

/// `netstat -an` lines look like `  TCP    0.0.0.0:55435    0.0.0.0:0    LISTENING`.
/// Netplay means either we host (a socket LISTENING on the port) or we joined someone (a
/// connection whose foreign side is the port). A plain outgoing connection that the system
/// happened to give the local port 55435 (it lies in the ephemeral range) is not netplay.
pub fn netstat_has_port(text: &str, port: u16) -> bool {
    let want = port.to_string();
    let port_of = |a: &str| a.rsplit(':').next() == Some(want.as_str());
    text.lines().any(|l| {
        let cols: Vec<&str> = l.split_whitespace().collect();
        cols.len() >= 3
            && cols[0].starts_with("TCP")
            && (port_of(cols[2]) || (port_of(cols[1]) && cols.get(3).is_some_and(|s| s.eq_ignore_ascii_case("LISTENING"))))
    })
}

/// `/proc/net/tcp` lines look like `0: 0100007F:D88B 00000000:0000 0A ...`.
pub fn proc_net_has_port(text: &str, port: u16) -> bool {
    let want = format!("{port:04X}");
    text.lines().skip(1).any(|l| {
        let cols: Vec<&str> = l.split_whitespace().collect();
        // Same rule as netstat: listening on the port (state 0A), or connected to it.
        let port_of = |a: &str| a.rsplit(':').next() == Some(want.as_str());
        cols.len() > 2 && (port_of(cols[2]) || (port_of(cols[1]) && cols.get(3) == Some(&"0A")))
    })
}

/// Checks everything that forbids changing the running game. `cfg` is the RetroArch settings.
pub fn safety_check(cfg: Option<&CfgInfo>) -> Option<Block> {
    let netplay_port = cfg.map(|c| c.netplay_port).unwrap_or(DEFAULT_NETPLAY_PORT);
    if cfg.map(|c| c.hardcore).unwrap_or(false) {
        return Some(Block::Hardcore);
    }
    if netplay_socket_open(netplay_port) {
        return Some(Block::Netplay);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_replies() {
        assert_eq!(parse_status("GET_STATUS CONTENTLESS"), Some(Status::NoGame));
        assert_eq!(
            parse_status("GET_STATUS PLAYING mGBA,kwezttest,crc32=188EA833\n"),
            Some(Status::Running { paused: false, system: "mGBA".into(), game: "kwezttest".into(), crc32: Some("188ea833".into()) })
        );
        assert_eq!(
            parse_status("GET_STATUS PAUSED snes,Mario, The Game"),
            Some(Status::Running { paused: true, system: "snes".into(), game: "Mario, The Game".into(), crc32: None })
        );
        assert_eq!(parse_status("nonsense"), None);
    }

    #[test]
    fn memory_replies() {
        assert_eq!(parse_read_reply("READ_CORE_MEMORY c000 29 00 FF"), Ok(vec![0x29, 0, 0xff]));
        assert_eq!(parse_read_reply("READ_CORE_MEMORY 10 -1 no memory map defined"), Err(MemoryError::NoMemoryMap));
        assert_eq!(parse_write_reply("WRITE_CORE_MEMORY c010 2"), Ok(2));
        assert_eq!(parse_write_reply("WRITE_CORE_MEMORY 20 -1 descriptor data is readonly"), Err(MemoryError::ReadOnly));
    }

    #[test]
    fn cfg_editing() {
        let text = "video_driver = \"gl\"\nnetwork_cmd_enable = \"false\"\n";
        let t = cfg_set(text, "network_cmd_enable", "true");
        assert_eq!(cfg_get(&t, "network_cmd_enable").as_deref(), Some("true"));
        assert_eq!(cfg_get(&t, "video_driver").as_deref(), Some("gl"));
        let t2 = cfg_set(&t, "network_cmd_port", "55355");
        assert!(t2.ends_with("network_cmd_port = \"55355\"\n"));
        let info = cfg_info("cheevos_enable = \"true\"\ncheevos_hardcore_mode_enable = \"true\"\n");
        assert!(info.hardcore && !info.network_commands && info.port == DEFAULT_PORT);
    }

    #[test]
    fn netplay_port_in_proc() {
        let t = "  sl  local_address rem_address   st\n   0: 0100007F:D88B 00000000:0000 0A 0\n";
        assert!(proc_net_has_port(t, 55435));
        assert!(!proc_net_has_port(t, 55355));
        // An outgoing connection that merely got local port 55435 (D88B) is not netplay.
        let out = "  sl  local_address rem_address   st\n   0: 0100007F:D88B 0100007F:01BB 01 0\n";
        assert!(!proc_net_has_port(out, 55435));
        let joined = "  sl  local_address rem_address   st\n   0: 0100007F:C350 0100007F:D88B 01 0\n";
        assert!(proc_net_has_port(joined, 55435));
    }

    #[test]
    fn netplay_port_in_netstat() {
        let t = "Active Connections\n\n  Proto  Local Address          Foreign Address        State\n  TCP    0.0.0.0:135            0.0.0.0:0              LISTENING\n  TCP    [::]:55435             [::]:0                 LISTENING\n";
        assert!(netstat_has_port(t, 55435));
        assert!(!netstat_has_port(t, 55355));
        let out = "  TCP    10.1.0.4:55435         20.42.73.29:443        ESTABLISHED\n";
        assert!(!netstat_has_port(out, 55435));
        let joined = "  TCP    10.1.0.4:50000         20.42.73.29:55435      ESTABLISHED\n";
        assert!(netstat_has_port(joined, 55435));
    }

    #[test]
    fn banner_is_one_line() {
        assert_eq!(banner_text("a\nb"), "a b");
    }

    #[test]
    fn talks_udp_to_a_fake_retroarch() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            let mut buf = [0u8; 512];
            let (n, from) = server.recv_from(&mut buf).unwrap();
            assert_eq!(&buf[..n], b"GET_STATUS");
            server.send_to(b"GET_STATUS PLAYING mGBA,x,crc32=1\n", from).unwrap();
            let (n, from) = server.recv_from(&mut buf).unwrap();
            assert_eq!(&buf[..n], b"WRITE_CORE_MEMORY c010 ab 01");
            server.send_to(b"WRITE_CORE_MEMORY c010 2\n", from).unwrap();
        });
        let ra = RetroArch::new("127.0.0.1", port).unwrap();
        assert!(matches!(ra.status().unwrap(), Status::Running { paused: false, .. }));
        assert_eq!(ra.write_memory(0xc010, &[0xab, 1]).unwrap(), Ok(2));
        t.join().unwrap();
    }
}
