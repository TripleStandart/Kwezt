//! Kwezt shared core.
//!
//! - [`grading`]: turns a task or habit into Favor (finished) or Debt (missed). Tested
//!   against the shared fixtures in `fixtures/grading/`.
//! - [`capture`]: parses quick-capture lines such as `Fix bike #hard ~30m !1 +Home`.
//! - [`ledger`]: the append-only event log. Balances are always computed, never stored.
//! - [`sync`]: folder sync. Each device writes only its own event file; merging is a union.

pub mod capture;
pub mod grading;
pub mod ledger;
pub mod sync;
