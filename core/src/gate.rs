//! The launcher gate: decides whether a game may start (design doc, Tier 1.5 layer 1).
//!
//! The gate only decides and then starts the game as a normal program. It never injects into,
//! reads or signals the game, so it is safe for online and anti-cheat games too.
//!
//! All numbers are PROVISIONAL defaults (design doc: Debt tiers and playtime prices are not
//! fixed yet) and can be changed in `games.json`.

use crate::ledger::Balance;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateMode {
    /// Games start freely; only Debt at or above the limit blocks them (Debt tier 3).
    DebtOnly,
    /// Games also need playtime bought with Favor; the time counts down while they run.
    Playtime,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GateRules {
    pub mode: GateMode,
    /// Debt that locks games (Debt tier 3). Provisional: 100.
    pub debt_limit: i64,
    /// Override: wait this long, type a reason, and take this much Debt. Provisional: 60 s, 20.
    pub override_wait_secs: u64,
    pub override_debt: i64,
    /// Favor for one hour of playtime. Provisional: 60 (one hard task is about 30-40).
    pub playtime_favor_per_hour: i64,
    /// Warning this many seconds before playtime runs out. Design doc: 5 minutes.
    pub warn_before_secs: i64,
}

impl Default for GateRules {
    fn default() -> Self {
        GateRules {
            mode: GateMode::DebtOnly,
            debt_limit: 100,
            override_wait_secs: 60,
            override_debt: 20,
            playtime_favor_per_hour: 60,
            warn_before_secs: 300,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Start the game. `playtime_secs` is the time left when vouchers count (Playtime mode).
    Allow { playtime_secs: Option<i64> },
    Block(BlockReason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockReason {
    Debt { debt: i64, limit: i64 },
    NoPlaytime { favor: i64, cost_per_hour: i64 },
}

impl std::fmt::Display for BlockReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BlockReason::Debt { debt, limit } => {
                write!(f, "Games are locked: your Debt is {debt} (the lock starts at {limit}). Finish a task or pay Debt to unlock.")
            }
            BlockReason::NoPlaytime { favor, cost_per_hour } => write!(
                f,
                "No playtime left. Buy some with Favor: kwezt-games playtime buy 30 ({cost_per_hour} Favor per hour; you have {favor} Favor)."
            ),
        }
    }
}

pub fn decide(b: &Balance, rules: &GateRules) -> Decision {
    if b.debt >= rules.debt_limit {
        return Decision::Block(BlockReason::Debt { debt: b.debt, limit: rules.debt_limit });
    }
    match rules.mode {
        GateMode::DebtOnly => Decision::Allow { playtime_secs: None },
        GateMode::Playtime if b.playtime_secs > 0 => Decision::Allow { playtime_secs: Some(b.playtime_secs) },
        GateMode::Playtime => Decision::Block(BlockReason::NoPlaytime { favor: b.favor, cost_per_hour: rules.playtime_favor_per_hour }),
    }
}

/// Favor for `minutes` of playtime, rounded up so a minute is never free.
pub fn playtime_cost(minutes: i64, rules: &GateRules) -> i64 {
    (minutes * rules.playtime_favor_per_hour + 59) / 60
}

/// What the countdown should do now, given the seconds left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    Fine,
    /// Send the "N minutes left" warning (once).
    Warn,
    /// Time is up: remind (repeated every few minutes; the game is never closed by force).
    TimeUp,
}

pub fn tick(left_secs: i64, warned: bool, rules: &GateRules) -> Tick {
    if left_secs <= 0 {
        Tick::TimeUp
    } else if left_secs <= rules.warn_before_secs && !warned {
        Tick::Warn
    } else {
        Tick::Fine
    }
}

/// An override reason must say something: at least 10 characters that are not spaces.
pub fn reason_ok(reason: &str) -> bool {
    reason.chars().filter(|c| !c.is_whitespace()).count() >= 10
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bal(favor: i64, debt: i64, playtime_secs: i64) -> Balance {
        Balance { favor, debt, playtime_secs, ..Balance::default() }
    }

    #[test]
    fn debt_lock() {
        let r = GateRules::default();
        assert_eq!(decide(&bal(0, 99, 0), &r), Decision::Allow { playtime_secs: None });
        assert_eq!(decide(&bal(0, 100, 0), &r), Decision::Block(BlockReason::Debt { debt: 100, limit: 100 }));
    }

    #[test]
    fn playtime_mode() {
        let r = GateRules { mode: GateMode::Playtime, ..GateRules::default() };
        assert_eq!(decide(&bal(50, 0, 600), &r), Decision::Allow { playtime_secs: Some(600) });
        assert!(matches!(decide(&bal(50, 0, 0), &r), Decision::Block(BlockReason::NoPlaytime { .. })));
        assert!(matches!(decide(&bal(50, 150, 600), &r), Decision::Block(BlockReason::Debt { .. })));
    }

    #[test]
    fn costs_and_ticks() {
        let r = GateRules::default();
        assert_eq!(playtime_cost(60, &r), 60);
        assert_eq!(playtime_cost(1, &r), 1);
        assert_eq!(playtime_cost(30, &GateRules { playtime_favor_per_hour: 45, ..r.clone() }), 23);
        assert_eq!(tick(1000, false, &r), Tick::Fine);
        assert_eq!(tick(300, false, &r), Tick::Warn);
        assert_eq!(tick(300, true, &r), Tick::Fine);
        assert_eq!(tick(0, true, &r), Tick::TimeUp);
        assert!(!reason_ok("   meh  "));
        assert!(reason_ok("friend visiting tonight"));
    }
}
