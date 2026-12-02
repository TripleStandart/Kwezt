# Kwezt in games

Tier 1.5: game integration with no per-game code. Kwezt never touches online play:
RetroAchievements hardcore mode or a netplay session turn pauses and boons off (banners still show).

## RetroArch (`kwezt-games`)

Uses RetroArch's Network Control Interface (UDP port 55355). Tested end to end in CI against
RetroArch 1.18 (the Linux Mint 22 version) with the mGBA core: `retroarch/integration_test.sh`.

| What | How |
| --- | --- |
| Banner when a quest is finished or missed | `SHOW_MSG`, from `kwezt-games watch` following the ledger (also events synced from the phone) |
| Bane: missed graded quest pauses the game | `PAUSE_TOGGLE` + `GET_STATUS`; 10 s per miss, at most 60 s, re-pauses if unpaused early |
| Boon: spend Favor to change the game | `WRITE_CORE_MEMORY` from a boon pack; Favor is only spent if the write worked |

Settings (optional) in `games.json` in the Kwezt data folder:
`{ "pause_on_miss_secs": 10, "pause_max_secs": 60, "banners": true, "host": "127.0.0.1", "port": 0 }`
(port 0 = read it from retroarch.cfg).

### Boon packs

JSON files in the `boons` folder (`kwezt-games where` shows it). Example: `retroarch/kwezt-test.json`
for the test program `retroarch/make_test_rom.py` builds. Format: see `core/src/boons.rs`.
Addresses are RetroArch memory-map addresses (hex); `kwezt-games peek <addr>` shows memory.
Memory boons need a core with a memory map (mGBA, Gambatte, Snes9x, Genesis Plus GX, FCEUmm...).
Nestopia has none: `kwezt-games status` says so.

### Limits found in the spike

- RetroArch's network interface cannot load cheat files, and `CHEAT_TOGGLE` only flips the
  selected cheat without saying whether it is on, so boons use direct memory writes instead.
- RetroArch's own cheat-search addresses (`cheatN_address`) are offsets into its memory buffer,
  not the addresses `WRITE_CORE_MEMORY` uses, so they cannot be copied into packs as they are.
- Netplay is detected from open sockets on the netplay port (Linux only for now).
