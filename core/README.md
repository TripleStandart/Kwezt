# kwezt-core

The shared Rust core of Kwezt (milestone M0). The Godot app, the Android helpers and the
desktop helper will all use it, so the rules are written once.

| Module | What it does |
| --- | --- |
| `grading` | W = D × T × S, Favor and Debt. Numbers come from `fixtures/grading/tables.json` |
| `capture` | Quick-capture syntax: `Fix bike #hard ~30m !1 @tomorrow +Home` |
| `ledger` | Append-only event log; balances are always computed, never stored |
| `sync` | Folder sync: each device writes only `kwezt-sync/events/<device>.jsonl`; merge = union |
| `profile` | Whose data this is: a random profile key shared by one person's devices (`profile.json`, never synced) |
| `lan` | Local network sync: mDNS discovery, pairing by code (SPAKE2), encrypted sessions (Noise), background service |
| `sp` | Super Productivity adapter: reads tasks over SP's Local REST API (read-only); fixed event ids so nothing pays twice |
| `http` | Tiny loopback-only HTTP client for the adapters (no proxy, no TLS, 127.0.0.1 only) |

Binaries: `kwezt` (command line, `kwezt help`) and `kwezt-grade` (fixture adapter).

## Build and test (Linux Mint)

1. Install Rust once: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`, then open a new terminal.
2. `cd kwezt/core && cargo test`. *You see:* every `test result: ok`.
3. `cargo build --release`. *You see:* `target/release/kwezt`.
4. From the repo root: `python3 fixtures/check.py --impl core/target/release/kwezt-grade`.
   *You see:* `All 50 cases passed.`

Not yet in the core: habit/recurrence rules (`fixtures/habits/`), the Super Productivity adapter,
the shop, the Collector and enforcement.
