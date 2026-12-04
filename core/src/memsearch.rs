//! Guided memory search: find where an emulated game keeps a number (lives, coins, health) by
//! narrowing down its RAM as the number changes, so anyone can make a boon pack without code.
//!
//! Every address starts as a candidate in four ways of storing a number: one byte, one byte that
//! is one less than what the screen shows (lives often start at 0), one BCD byte (scores, coins on
//! older consoles) and two bytes little-endian. Each step keeps the candidates that fit what the
//! player saw: the exact number, or "went up", "went down", "changed", "stayed the same".
//! Reading memory is all a search does; only the final test writes to the game.

use serde::{Deserialize, Serialize};

/// How a number may be stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    U8,
    U8Minus1,
    Bcd,
    U16,
}

pub const KINDS: [Kind; 4] = [Kind::U8, Kind::U8Minus1, Kind::Bcd, Kind::U16];

impl Kind {
    fn bit(self) -> u8 {
        match self {
            Kind::U8 => 1,
            Kind::U8Minus1 => 2,
            Kind::Bcd => 4,
            Kind::U16 => 8,
        }
    }

    /// The number the screen would show for the bytes at `i`, if they can hold one.
    pub fn value(self, mem: &[u8], i: usize) -> Option<i64> {
        let b = *mem.get(i)?;
        match self {
            Kind::U8 => Some(b as i64),
            Kind::U8Minus1 => Some(b as i64 + 1),
            Kind::Bcd => (b >> 4 <= 9 && b & 0xF <= 9).then(|| (b >> 4) as i64 * 10 + (b & 0xF) as i64),
            Kind::U16 => mem.get(i + 1).map(|&h| b as i64 | (h as i64) << 8),
        }
    }

    /// The bytes that make the screen show `n`.
    pub fn encode(self, n: i64) -> Option<Vec<u8>> {
        match self {
            Kind::U8 => (0..=255).contains(&n).then(|| vec![n as u8]),
            Kind::U8Minus1 => (1..=256).contains(&n).then(|| vec![(n - 1) as u8]),
            Kind::Bcd => (0..=99).contains(&n).then(|| vec![(((n / 10) << 4) | (n % 10)) as u8]),
            Kind::U16 => (0..=0xFFFF).contains(&n).then(|| vec![(n & 0xFF) as u8, (n >> 8) as u8]),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::U8 => "1 byte",
            Kind::U8Minus1 => "1 byte, counts from 0",
            Kind::Bcd => "1 byte, BCD",
            Kind::U16 => "2 bytes",
        }
    }
}

/// What the player saw since the last look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    Is(i64),
    Up,
    Down,
    Changed,
    Same,
}

impl Seen {
    /// Reads the player's answer: a number, or u/d/c/s (also the full words).
    pub fn parse(s: &str) -> Option<Seen> {
        let s = s.trim().to_lowercase();
        if let Ok(n) = s.parse::<i64>() {
            return Some(Seen::Is(n));
        }
        match s.as_str() {
            "u" | "up" | "more" | "+" => Some(Seen::Up),
            "d" | "down" | "less" | "-" => Some(Seen::Down),
            "c" | "changed" => Some(Seen::Changed),
            "s" | "same" | "=" => Some(Seen::Same),
            _ => None,
        }
    }
}

/// A block of the game's RAM, at its RetroArch memory-map address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Region {
    pub start: u32,
    pub len: u32,
}

/// Where RAM usually sits, by console. Tried in order; the first readable one wins.
/// These are per console, never per game.
pub fn ram_regions(system: &str) -> Vec<(&'static str, Vec<Region>)> {
    let r = |start, len| Region { start, len };
    let all = vec![
        ("Game Boy Advance", vec![r(0x0200_0000, 0x40000), r(0x0300_0000, 0x8000)]),
        ("Super Nintendo", vec![r(0x7E_0000, 0x20000)]),
        ("Mega Drive / Genesis", vec![r(0xFF_0000, 0x10000)]),
        ("NES", vec![r(0x0000, 0x0800)]),
        ("Game Boy / Master System", vec![r(0xC000, 0x2000)]),
    ];
    let s = system.to_lowercase();
    // Cores that run one console go straight to it; mGBA, Genesis Plus GX and others probe.
    let first = if ["nes", "fceu", "mesen", "quicknes", "nestopia"].iter().any(|k| s.contains(k)) && !s.contains("snes") {
        Some("NES")
    } else if ["snes", "bsnes", "mesen-s"].iter().any(|k| s.contains(k)) {
        Some("Super Nintendo")
    } else if ["gambatte", "sameboy", "gearboy", "tgbdual"].iter().any(|k| s.contains(k)) {
        Some("Game Boy / Master System")
    } else {
        None
    };
    match first {
        Some(name) => all.into_iter().filter(|(n, _)| *n == name).collect(),
        None => all.into_iter().filter(|(n, _)| *n != "NES").collect(),
    }
}

/// A search in progress. `mem` holds the last look at every region, `alive` one bit per kind
/// for each address.
#[derive(Debug, Clone, PartialEq)]
pub struct Search {
    pub name: String,
    pub regions: Vec<Region>,
    pub mem: Vec<Vec<u8>>,
    pub alive: Vec<Vec<u8>>,
    pub steps: u32,
}

/// One remaining candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub address: u32,
    pub kind: Kind,
    pub value: i64,
}

impl Search {
    pub fn new(name: &str, regions: Vec<Region>, mem: Vec<Vec<u8>>) -> Search {
        let alive = mem.iter().map(|m| vec![0x0F; m.len()]).collect();
        let mut s = Search { name: name.to_string(), regions, mem, alive, steps: 0 };
        // Drop kinds that cannot exist at an address (a 2-byte number at the last byte).
        for r in 0..s.mem.len() {
            for i in 0..s.mem[r].len() {
                for k in KINDS {
                    if k.value(&s.mem[r], i).is_none() && k != Kind::Bcd {
                        s.alive[r][i] &= !k.bit();
                    }
                }
            }
        }
        s
    }

    /// Places left: addresses that still fit in at least one way.
    pub fn count(&self) -> usize {
        self.alive.iter().flatten().filter(|&&b| b != 0).count()
    }

    /// Keeps only the candidates that fit what the player saw, given a new look at memory.
    pub fn step(&mut self, now: Vec<Vec<u8>>, seen: Seen) {
        for (r, mem_now) in now.iter().enumerate() {
            let before = &self.mem[r];
            for i in 0..mem_now.len().min(before.len()) {
                let mut bits = self.alive[r][i];
                if bits == 0 {
                    continue;
                }
                for k in KINDS {
                    if bits & k.bit() == 0 {
                        continue;
                    }
                    let keep = match (k.value(before, i), k.value(mem_now, i)) {
                        (Some(a), Some(b)) => match seen {
                            Seen::Is(n) => b == n,
                            Seen::Up => b > a,
                            Seen::Down => b < a,
                            Seen::Changed => b != a,
                            Seen::Same => b == a,
                        },
                        // Not valid BCD now: only "changed" can still fit.
                        _ => false,
                    };
                    if !keep {
                        bits &= !k.bit();
                    }
                }
                self.alive[r][i] = bits;
            }
        }
        self.mem = now;
        self.steps += 1;
    }

    /// Up to `max` remaining places, one per address, in the most usual way of storing a number
    /// that still fits there (one byte first).
    pub fn candidates(&self, max: usize) -> Vec<Candidate> {
        let mut out = Vec::new();
        for (r, region) in self.regions.iter().enumerate() {
            for (i, &bits) in self.alive[r].iter().enumerate() {
                if let Some(k) = KINDS.into_iter().find(|k| bits & k.bit() != 0) {
                    if let Some(value) = k.value(&self.mem[r], i) {
                        out.push(Candidate { address: region.start + i as u32, kind: k, value });
                        if out.len() >= max {
                            return out;
                        }
                    }
                }
            }
        }
        out
    }

    /// Takes one candidate out, e.g. after the player said a test write did nothing.
    pub fn drop_candidate(&mut self, c: &Candidate) {
        for (r, region) in self.regions.iter().enumerate() {
            if c.address >= region.start && c.address < region.start + region.len {
                if let Some(b) = self.alive[r].get_mut((c.address - region.start) as usize) {
                    *b &= !c.kind.bit();
                }
            }
        }
    }

    // A small file format so a search survives between commands: a JSON header line, then the
    // memory and alive bytes of each region.
    pub fn to_bytes(&self) -> Vec<u8> {
        let head = serde_json::json!({ "name": self.name, "regions": self.regions, "steps": self.steps });
        let mut out = head.to_string().into_bytes();
        out.push(b'\n');
        for (m, a) in self.mem.iter().zip(&self.alive) {
            out.extend_from_slice(m);
            out.extend_from_slice(a);
        }
        out
    }

    pub fn from_bytes(b: &[u8]) -> Result<Search, String> {
        let nl = b.iter().position(|&c| c == b'\n').ok_or("search file is damaged")?;
        let head: serde_json::Value = serde_json::from_slice(&b[..nl]).map_err(|e| e.to_string())?;
        let regions: Vec<Region> = serde_json::from_value(head["regions"].clone()).map_err(|e| e.to_string())?;
        let mut pos = nl + 1;
        let (mut mem, mut alive) = (Vec::new(), Vec::new());
        for r in &regions {
            let n = r.len as usize;
            if b.len() < pos + 2 * n {
                return Err("search file is damaged".into());
            }
            mem.push(b[pos..pos + n].to_vec());
            alive.push(b[pos + n..pos + 2 * n].to_vec());
            pos += 2 * n;
        }
        Ok(Search {
            name: head["name"].as_str().unwrap_or("").to_string(),
            regions,
            mem,
            alive,
            steps: head["steps"].as_u64().unwrap_or(0) as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(len: u32) -> Vec<Region> {
        vec![Region { start: 0xC000, len }]
    }

    #[test]
    fn finds_lives_in_two_steps() {
        let mut m = vec![0u8; 64];
        m[0x10] = 3; // lives
        m[0x20] = 3; // something else that happens to be 3
        let mut s = Search::new("lives", region(64), vec![m.clone()]);
        assert_eq!(s.count(), 64);
        m[0x10] = 2;
        s.step(vec![m.clone()], Seen::Is(2));
        let c = s.candidates(10);
        assert!(c.iter().any(|c| c.address == 0xC010 && c.kind == Kind::U8));
        assert!(!c.iter().any(|c| c.address == 0xC020 && c.kind == Kind::U8));
        m[0x10] = 5;
        m[0x30] = 9;
        s.step(vec![m.clone()], Seen::Up);
        let c = s.candidates(10);
        assert_eq!(c[0], Candidate { address: 0xC010, kind: Kind::U8, value: 5 });
    }

    #[test]
    fn counts_from_zero_and_bcd() {
        let mut m = vec![0u8; 8];
        m[1] = 2; // shows 3 lives
        m[2] = 0x12; // shows 12 coins
        let mut s = Search::new("x", region(8), vec![m.clone()]);
        s.step(vec![m.clone()], Seen::Is(3));
        assert!(s.candidates(50).iter().any(|c| c.address == 0xC001 && c.kind == Kind::U8Minus1));
        let mut s = Search::new("x", region(8), vec![m.clone()]);
        s.step(vec![m.clone()], Seen::Is(12));
        let c = s.candidates(50);
        assert!(c.iter().any(|c| c.address == 0xC002 && c.kind == Kind::Bcd));
        assert_eq!(Kind::Bcd.encode(12), Some(vec![0x12]));
        assert_eq!(Kind::U8Minus1.encode(9), Some(vec![8]));
        assert_eq!(Kind::U16.encode(300), Some(vec![0x2C, 0x01]));
    }

    #[test]
    fn same_and_changed_and_round_trip() {
        let mut m = vec![0u8; 16];
        let mut s = Search::new("hp", region(16), vec![m.clone()]);
        m[4] = 7;
        s.step(vec![m.clone()], Seen::Changed);
        s.step(vec![m.clone()], Seen::Same);
        let c = s.candidates(50);
        assert!(c.iter().all(|c| c.address == 0xC004 || c.address == 0xC003));
        let back = Search::from_bytes(&s.to_bytes()).unwrap();
        assert_eq!(back, s);
        let first = c[0];
        let mut s2 = back;
        for _ in 0..4 {
            let top = s2.candidates(1)[0];
            if top.address != first.address { break; }
            s2.drop_candidate(&top);
        }
        assert_eq!(s2.count(), s.count() - 1);
    }

    #[test]
    fn parses_answers_and_picks_regions() {
        assert_eq!(Seen::parse(" 4 "), Some(Seen::Is(4)));
        assert_eq!(Seen::parse("U"), Some(Seen::Up));
        assert_eq!(Seen::parse("same"), Some(Seen::Same));
        assert_eq!(Seen::parse("x"), None);
        assert_eq!(ram_regions("FCEUmm")[0].0, "NES");
        assert_eq!(ram_regions("Snes9x")[0].0, "Super Nintendo");
        assert_eq!(ram_regions("mGBA")[0].0, "Game Boy Advance");
        assert!(ram_regions("mGBA").iter().all(|(n, _)| *n != "NES"));
    }
}
