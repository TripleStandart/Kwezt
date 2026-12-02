//! Kwezt shared core.
//!
//! - [`grading`]: turns a task or habit into Favor (finished) or Debt (missed). Tested
//!   against the shared fixtures in `fixtures/grading/`.
//! - [`capture`]: parses quick-capture lines such as `Fix bike #hard ~30m !1 +Home`.
//! - [`ledger`]: the append-only event log. Balances are always computed, never stored.
//! - [`retroarch`]: RetroArch network commands: banners, pause, memory (Tier 1.5 games).
//! - [`boons`]: boon packs: Favor rewards that change a running game, as JSON files.
//! - [`sync`]: folder sync. Each device writes only its own event file; merging is a union.

pub mod boons;
pub mod capture;
pub mod grading;
pub mod ledger;
pub mod retroarch;
pub mod sync;
