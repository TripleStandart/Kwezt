//! Kwezt shared core.
//!
//! - [`app_api`]: JSON command interface for app front ends (Android through JNI).
//!
//! - [`grading`]: turns a task or habit into Favor (finished) or Debt (missed). Tested
//!   against the shared fixtures in `fixtures/grading/`.
//! - [`habits`]: recurring tasks, frequency habits, growing rewards, bad habits (fixtures/habits).
//! - [`capture`]: parses quick-capture lines such as `Fix bike #hard ~30m !1 +Home`.
//! - [`ledger`]: the append-only event log. Balances are always computed, never stored.
//! - [`retroarch`]: RetroArch network commands: banners, pause, memory (Tier 1.5 games).
//! - [`achievements`]: RetroAchievements unlocks pay a small, capped Favor bonus.
//! - [`gate`]: launcher gate rules: Debt lock, playtime vouchers, firm override.
//! - [`boons`]: boon packs: Favor rewards that change a running game, as JSON files.
//! - [`sp`]: reads Super Productivity tasks (Local REST API, read-only) into ledger events.
//! - [`http`]: tiny loopback-only HTTP client used by the adapters.
//! - [`sync`]: folder sync. Each device writes only its own event file; merging is a union.
//! - [`profile`]: whose data this is: a profile key shared by one person's devices.
//! - [`lan`]: local network sync: discovery (mDNS), pairing by code, encrypted sessions.

pub mod app_api;
pub mod boons;
pub mod achievements;
pub mod capture;
pub mod gate;
pub mod grading;
pub mod habits;
pub mod lan;
pub mod ledger;
pub mod profile;
pub mod retroarch;
/// Valve KeyValues text files (Steam config), used by the Steam launch gate.
pub mod vdf;
/// Gate Steam games by editing their Launch Options (Steam closed).
pub mod steam_gate;
/// Programs kept from starting while games are locked, and the guard that watches for them.
pub mod blocklist;
pub mod memsearch;
pub mod logwatch;
pub mod bridge;
pub mod consolepack;
pub mod http;
pub mod items;
pub mod sp;
pub mod sync;
pub mod reminders;
/// Chests, Boon cards, buffs, levels, badges, the shop, the Collector and progress stats.
pub mod rewards;
/// Breaking bad habits: clean streaks, urges that pay, honest slips, the weekly target review.
pub mod bad;
pub mod views;
pub mod progress;
