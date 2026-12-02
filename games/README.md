# Kwezt in games

Tier 1.5: game integration with no per-game code. Kwezt never touches online play:
RetroAchievements hardcore mode or a netplay session turn pauses and boons off (banners still show).

## Desktop overlay (`overlay/`, `kwezt-games overlay`)

A small Godot program: a transparent, borderless, always-on-top window over the whole screen that
lets every click through. It starts `kwezt-games watch --feed` and draws what that prints (one JSON
object per line: `hud` with Favor/Debt/playtime, `banner` with kind and text): a 4-second banner at
the top centre and a small HUD in a corner. Banners RetroArch already showed in the game are not
repeated. `kwezt-games overlay start|stop|autostart on|off`; the overlay must sit next to
kwezt-games. Settings (optional) in `overlay.json` in the data folder:
`{ "hud": true, "corner": "top_right" }` (top_left, bottom_left, bottom_right).
Transparency needs a compositor (Cinnamon on Linux Mint has one; Windows always does). Games in
exclusive fullscreen hide every desktop window, so the overlay shows only over windowed or
borderless games. Tested: `overlay/tests/test_overlay_state.gd` in CI, and rendered under Xvfb.

## Launcher gate (`kwezt-games gate`)

Wraps any game's start command: Steam Launch Options `"/path/kwezt-games" gate -- %command%`
(`kwezt-games steam-line` prints it), Lutris "Command prefix", Heroic "Wrapper". The gate only decides
and then starts the game normally; it never touches the game, so it is safe for online games.

- Debt at or above `debt_limit` (Debt tier 3, provisional 100) locks games.
- Mode `debt_only` (default): otherwise games start freely. Mode `playtime`: gated games also need
  playtime vouchers (`kwezt-games playtime buy 30`, provisional 60 Favor per hour). Time counts down
  while the game runs (written to the ledger every 5 min and at exit), with a warning 5 min before
  the end and a reminder when it runs out. Games are never closed by force; overtime is paid from
  the next voucher.
- Firm override: wait 60 s, type a reason, +20 Debt (provisional), logged as `debt_added`.
- Dialogs use zenity (installed on Linux Mint), since Steam starts games without a terminal;
  a terminal prompt otherwise. Only the regular Steam can run it; Flatpak Steam cannot see
  programs in your home folder.

Settings in `games.json`: `{ "gate": { "mode": "playtime", "debt_limit": 100, "override_wait_secs": 60,
"override_debt": 20, "playtime_favor_per_hour": 60, "warn_before_secs": 300 } }`. Tested by `gate_test.sh`.

## RetroAchievements (`kwezt-games ra`)

`kwezt-games ra connect <user> <web API key>` links your account (key from your RetroAchievements
settings page; stored in `retroachievements.json`, readable only by you). `watch` checks every 5 min,
`ra pull` checks now. Each unlock after linking pays half its points in Favor (at least 1), at most
50 Favor a day (provisional, `games.json` → `achievements`). Fixed event ids (`ra:ach:<id>`) mean
an unlock is never paid twice, even across devices. Tested by `achievements_test.sh`.

## Steam achievements (`kwezt-games steam`)

`kwezt-games steam connect <17-digit SteamID> <Web API key>` (key from steamcommunity.com/dev/apikey;
stored in `steam.json`, readable only by you). Using your own key, Steam answers even for a private
profile. `watch` checks the games you played in the last two weeks every 10 min, `steam pull` checks
now. Each new unlock pays 5 Favor (provisional, `achievements.steam_favor`), sharing the 50-a-day cap
with RetroAchievements. Ids `steam:ach:<appid>:<apiname>`, never paid twice. The game itself is never
touched (Web API only), so this is safe for online games. Tested by `achievements_test.sh`.

## RetroArch (`kwezt-games`)

Uses RetroArch's Network Control Interface (UDP port 55355). Tested end to end in CI against
RetroArch 1.18 (the Linux Mint 22 version) and RetroArch 1.19.1 for Windows, both with the mGBA
core: `retroarch/integration_test.sh`.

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
- Netplay is detected from open sockets on the netplay port (`/proc/net/tcp` on Linux, `netstat` on
  Windows). If the check cannot run, pauses and boons stay off.
