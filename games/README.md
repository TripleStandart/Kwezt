# Kwezt in games

Tier 1.5: game integration with no per-game code. Kwezt never touches online play:
RetroAchievements hardcore mode or a netplay session turn pauses and boons off (banners still show).

## Desktop overlay (`overlay/`, `kwezt-games overlay`)

A small Godot program that shows banners over the desktop and games, then quits. `kwezt-games
overlay start` runs `kwezt-games watch --overlay` in the background (pid in `overlay.pid`); when a
quest is finished or missed and RetroArch is not showing it, the watcher starts the overlay with
`-- --show <hex of JSON {banners:[{text,kind}], favor, debt, playtime_secs}>`. The window is only
the banner's size (640×190, top centre), transparent and click-through, and exists only for the
few seconds the banner shows. Why: an always-present full-screen transparent window on top makes
the desktop compositor blend every frame and blocks fullscreen optimisations, which slows games.
Rewards pop in with sparks, the Favor counting up and a soft chime (made in code); Debt banners stay
plain. Started with no arguments (double-click) it runs `kwezt-games overlay start` and shows an
"on" banner. Without the overlay program next to kwezt-games, banners come as desktop notifications.
`overlay.json` in the data folder: `{ "sound": true }`. `kwezt-games overlay start|stop|autostart on|off`.
The watcher reads the ledger again only when its size or time stamp changes.
Exclusive-fullscreen games hide desktop windows; there RetroArch's own banners still show.
Tested: `overlay/tests/test_overlay_state.gd` in CI, and rendered under Xvfb.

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
- No override (the person's rule, 2026-12-03): a locked game stays locked until Debt is paid or quests are done.
- Dialogs use zenity (installed on Linux Mint), since Steam starts games without a terminal;
  a terminal prompt otherwise. Only the regular Steam can run it; Flatpak Steam cannot see
  programs in your home folder.

Settings in `games.json`: `{ "gate": { "mode": "playtime", "debt_limit": 100,
"playtime_favor_per_hour": 60, "warn_before_secs": 300 }, "hud": false }`. Tested by `gate_test.sh`.

## Block list and background helper (`kwezt-games block`, `start`, `hud`)

`kwezt-games start` runs `watch --overlay` in the background (pid in `overlay.pid`; `autostart on`
adds it to the log-in, Linux autostart entry or Windows Run key). Besides banners it runs the block
list guard: every 2 s it lists running programs (Linux /proc; Windows tasklist names) and, while
`gate::decide` blocks, closes listed programs that *started* since the last look. Programs already
running when the lock begins are only reminded about every 5 min (no lost progress). The first look
after start only learns what runs. `block scan` suggests Steam (`steam`), each Steam game (command
line contains `steamapps/common/<dir>/`) and `.desktop` apps with `Categories=Game` (program name, or
the Flatpak app id); nothing is added without the person (their rule). List in `blocklist.json`.
Tested by `guard_test.sh`. `hud on` sets `"hud": true`: the helper writes `hud.json` (Favor, Debt,
lock, top 3 tasks from `items::focus`) when it changes and keeps a `-- --hud <file>` overlay
window in the top-right corner (always on top, click-through; it quits when the helper stops).

## Achievements (test mode only)

Design rule: Favor only comes from tasks and habits, never from gaming. So `kwezt-games ra ...` and
`kwezt-games steam ...` refuse to run unless `games.json` has `"achievements": { "test_mode": true }`,
and `watch` never polls them otherwise. Test mode exists only to exercise the code: RetroAchievements
unlocks pay half their points, Steam unlocks 5 Favor, at most 50 a day together. Keys are stored in
`retroachievements.json` / `steam.json` (readable only by you); event ids `ra:ach:<id>` and
`steam:ach:<appid>:<apiname>` keep an unlock from counting twice. Tested by `achievements_test.sh`.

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

### Guided memory search (`kwezt-games find`)

Makes a boon pack for any game whose core has a memory map, with no code. `find` (in a terminal)
asks what to change and the number on screen, then after each change in the game keeps only the
memory places that fit (`core/src/memsearch.rs`): every byte starts as a candidate stored four ways
(1 byte, 1 byte counting from 0, BCD, 2 bytes little-endian). RAM ranges are per console, found by
probing which one RetroArch can read (GBA, SNES, Mega Drive, NES, Game Boy / Master System). Only
the final test writes, after asking. Steps also work one by one: `find start <name>`,
`find <number>|up|down|changed|same`, `find list`, `find test <n>`, `find no`,
`find save <value> <cost> [seconds] [title]`, `find stop`. The search is kept in `search.bin`.

### Boons in the shop

The helper (`kwezt-games start`) writes every boon of every pack into the synced `game_boons`
setting (checked every 30 s, written only when it changed). `rewards::shop_items` lists them as
`game` items with ids `boon:<game slug>:<boon id>`, so they can be bought on any device; they are
never saved into the person's own shop list. When a bought, unclaimed boon's game runs, the helper
writes it (safety checks as for `buy`), shows a RetroArch message and appends `ItemRedeemed`
(`redeem:<bought id>`). Lasting boons are rewritten every second until their time is up. Items the
Collector holds wait until they are returned.

### Limits found in the spike

- RetroArch's network interface cannot load cheat files, and `CHEAT_TOGGLE` only flips the
  selected cheat without saying whether it is on, so boons use direct memory writes instead.
- RetroArch's own cheat-search addresses (`cheatN_address`) are offsets into its memory buffer,
  not the addresses `WRITE_CORE_MEMORY` uses, so they cannot be copied into packs as they are.
- Netplay is detected from open sockets on the netplay port (`/proc/net/tcp` on Linux, `netstat` on
  Windows). If the check cannot run, pauses and boons stay off.

## Log watchers (`kwezt-games logs`)

Many PC games write a text log. A watcher pack in the `watchers` folder of the data folder names the
log and rules; the helper reads only new lines every 2 s (at most 1 MB per look; a smaller file is
read from the start, as when a game starts a fresh `latest.log`). Reading a log never touches the
game, and no rule pays Favor. Format (`core/src/logwatch.rs`):

```json
{ "game": "Minecraft", "log": "~/.minecraft/logs/latest.log", "logs": ["%APPDATA%/.minecraft/logs/latest.log"],
  "rules": [
    { "when": "[CHAT] {player} has made the advancement [{what}]", "do": "banner", "text": "Advancement: {what}! Next quest: {next}" },
    { "when": "Saving and pausing game", "do": "stop_point" },
    { "when": "[CHAT] * was slain by *", "do": "count", "every": 5, "text": "{count} defeats. Quick quest: {next}" } ] }
```

Patterns are plain text found anywhere in a line: `*` is anything, `{name}` is anything that is kept
for the text. Texts can also use `{next}` (most urgent quest), `{favor}`, `{debt}`, `{playtime}`,
`{count}`, `{game}`. `stop_point` says "good moment to stop" when games are locked, playtime is used
up or a quest is overdue, and otherwise at most every 30 min suggests a quest due today.
`cooldown_secs` (default 20) limits how often a rule reacts. `logs add minecraft` installs the
starter pack; `logs test [game] [file]` runs a pack over a whole log and prints what it would do.
Tested by `logwatch_test.sh`.

## Console packs (`kwezt-games console`)

Boons for PC games with their own console, with no memory editing or trainers. A pack in the
`consoles` folder lists the game's program names, the console key and boons as lists of the game's
own console commands (`core/src/consolepack.rs`). When a bought boon's game is running and is the
window in front, the helper opens the console, types each command with Enter and closes it.
Linux uses `xdotool` (X11 only, not Wayland); Windows uses `SendInput` (scan code for the console
key, Unicode for text) through PowerShell. Program names also match inside a Proton/Wine command
line, but only as a whole file name. A game whose Steam folder holds an anti-cheat (EasyAntiCheat,
BattlEye, Vanguard, XIGNCODE, nProtect GameGuard) is refused. Keys a pack may use are a fixed small
set (`grave`, `F1`-`F12`, `Escape`, `Return`, optionally with `shift+`, `ctrl+` or `alt+`). A pack
with no console key types classic cheat codes straight into the game (GTA, Doom). Console boons join the shop through `game_boons` like
the retro boons and are claimed with `ItemRedeemed`. `console add <pack|all>`, `console list`,
`console check`, `console buy <boon>`. 18 starter packs (Skyrim, Fallout 3/4/NV, Oblivion and
Remastered, Morrowind, Half-Life 2, Gothic 1/2/3, Valheim, Subnautica, Bannerlord, GTA III/VC/SA,
Doom) live as JSON files in `core/packs/console/`. Tested by `console_test.sh` (an xterm stands in
for the game). **How it works and how to add a game: [PACKS.md](PACKS.md).**

## Mod bridges (`kwezt-games bridge`)

For games with a mod loader but no console. A small Kwezt mod in the game reads the bought boons
from `kwezt_boons.json` and appends what it gave to `kwezt_claims.txt`; the helper marks those
claimed. Mods: `games/mods/luanti`, `games/mods/balatro`. Tested by `bridge_test.sh`. Details in
[PACKS.md](PACKS.md#11-mod-bridges-games-with-a-mod-loader).
