# Game packs: how Kwezt gets boons into games, and how to add a game

This guide explains how game support works, game by game, and how anyone can add another game.
Most games need **one JSON file and no code**.

Contents:

1. [The big picture](#1-the-big-picture)
2. [Which kind of pack fits a game](#2-which-kind-of-pack-fits-a-game)
3. [Console and cheat-code packs, field by field](#3-console-and-cheat-code-packs-field-by-field)
4. [Add a game for yourself (no programming)](#4-add-a-game-for-yourself-no-programming)
5. [Add a game to Kwezt for everyone (a starter pack)](#5-add-a-game-to-kwezt-for-everyone-a-starter-pack)
6. [How typing works on Linux and Windows](#6-how-typing-works-on-linux-and-windows)
7. [Safety rules every pack follows](#7-safety-rules-every-pack-follows)
8. [The games that ship today](#8-the-games-that-ship-today)
9. [Troubleshooting](#9-troubleshooting)
10. [Other pack kinds (retro, log watchers)](#10-other-pack-kinds)
11. [Mod bridges: games with a mod loader](#11-mod-bridges-games-with-a-mod-loader)
12. [Every game picked so far, by effort](#12-every-game-picked-so-far-by-effort)

## 1. The big picture

```
 finish a task ──> Favor ──> buy a boon in the Shop (computer or phone)
                                   │
                                   ▼   synced ledger: "item_bought  boon:<game>:<boon>"
             kwezt-games (runs in the background) sees the boon is waiting
                                   │
         is the game running, in front, single player and without anti-cheat?
                     │ no: waits, says why once          │ yes
                                                         ▼
               opens the game's console, types the game's own commands, closes it
                                   │
                                   ▼   ledger: "item_redeemed"  (the boon is used up)
```

* A **pack** is a JSON file that describes one game: how to recognise its program, how to open its
  console, and a list of **boons**. Each boon has a name, a price in Favor and the commands to
  type.
* The helper (`kwezt-games start`) publishes every boon of every pack to the Shop under
  "In your games" (the synced `game_boons` setting). It refreshes every 30 seconds.
* Kwezt never edits memory, never runs a trainer, and never changes game files. It only presses the
  keys you would press yourself.

## 2. Which kind of pack fits a game

| The game has... | Pack kind | Work | Examples |
| --- | --- | --- | --- |
| a developer console (a key opens a text line) | console pack | one JSON file | Skyrim, Gothic, Valheim |
| classic cheat codes typed while playing | cheat-code pack (console pack with no key) | one JSON file | GTA III, Doom |
| neither, but a standard mod loader | mod bridge | a small mod per game + one JSON file | Luanti, Balatro (later Stardew, Inscryption) |
| a log file that says what happens | log watcher | one JSON file | Minecraft |
| a retro console version | RetroArch boon (memory search wizard) | `kwezt-games find` | any NES/SNES/GB/... game |

Before writing a pack, check three things:

1. **Single player?** Packs are for offline single player only.
2. **Anti-cheat?** Look in the game's folder for `EasyAntiCheat`, `BattlEye` and similar. If one is
   there, stop: Kwezt refuses that game (rule: never touch online or anti-cheat games).
3. **Console or codes?** Search "<game> console commands" or "<game> cheat codes". Note the key that
   opens the console, and anything you must switch on first (an ini line, a launch option, a word to
   type).

## 3. Console and cheat-code packs, field by field

A full example (`core/packs/console/gothic2.json`):

```json
{
  "game": "Gothic II",
  "steam_appid": "39510",
  "process": ["Gothic2.exe", "GOTHIC2.EXE"],
  "console": { "open": "F2", "close": "F2", "delay_ms": 250 },
  "note": "Once per game start: type MARVIN while walking around ...",
  "boons": [
    { "id": "potions", "name": "3 healing potions", "cost": 20,
      "commands": ["insert ItPo_Health_02", "insert ItPo_Health_02", "insert ItPo_Health_02"] }
  ]
}
```

| Field | Needed | What it means |
| --- | --- | --- |
| `game` | yes | The name shown in the Shop. It also makes the boon's shop id (`boon:gothic-ii:potions`), so don't rename it once people bought boons. |
| `steam_appid` | no | The Steam app id (the number in the store link). Kwezt uses it to find the game folder and check it for anti-cheat. Leave it out for non-Steam games. |
| `process` | yes | Program file names of the running game, e.g. `"Gothic2.exe"`. Under Proton/Wine Kwezt also finds the name inside the Wine command line. Add the Linux name too if there is a native version (`"valheim.x86_64"`). Find it in the game folder, or with `ps -e` (Linux) / Task Manager > Details (Windows) while the game runs. |
| `console.open` | no | The key that opens the console. Leave it empty (`""`) for cheat-code games: the text is then typed straight into the game. |
| `console.close` | no | The key that closes it again (often the same key). Empty = press nothing. |
| `console.delay_ms` | no | Wait after opening and after each command, in milliseconds. Default 150. Use 250 or more for slow consoles. |
| `console.enter` | no | Press Enter after each command. Default `true`. Set `false` for cheat codes, which work as soon as they are typed. |
| `note` | no | Shown in the Shop and by `console add`. Say here what the player must switch on once (ini line, launch option, magic word) and what the game turns off (achievements). |
| `boons[].id` | yes | Short id, lower case, no spaces. Used in `kwezt-games console buy <id>` and the shop id. |
| `boons[].name` | yes | What the player gets, e.g. "500 gold". |
| `boons[].cost` | yes | Price in Favor, above 0. A medium task pays about 40 to 60 Favor, so 15 to 80 is a good range. |
| `boons[].commands` | yes | The lines to type, in order. One line each, at most 200 characters, no line breaks. Repeat a line to give more than one of an item when the game has no amount (Gothic). |

**Allowed keys.** To keep packs from pressing odd combinations, keys come from a fixed list:
`grave` (the key left of 1; `asciitilde`, `asciicircum` and `dead_circumflex` mean the same key),
`F1` to `F12`, `Escape` and `Return`. Any of them may have `shift+`, `ctrl+` or `alt+` in front, e.g.
`alt+grave` (Bannerlord) or `shift+Return` (Subnautica). Kwezt presses the *physical* key, so a pack
written with `grave` also works on a German keyboard, where that key is `^`.

**Cheat-code packs** are console packs with `"open": ""` and `"enter": false`:

```json
{
  "game": "Grand Theft Auto: San Andreas", "steam_appid": "12120",
  "process": ["gta-sa.exe", "gta_sa.exe"],
  "console": { "open": "", "close": "", "enter": false },
  "boons": [ { "id": "hesoyam", "name": "Health, armor and $250,000", "cost": 50, "commands": ["HESOYAM"] } ]
}
```

Avoid codes that **switch something on and off** (god mode in Doom, `oxygen` in Subnautica): buying
the boon twice would switch it off again. Prefer codes that *give* something.

A blank template to copy: [`console-pack-template.json`](console-pack-template.json).

## 4. Add a game for yourself (no programming)

1. Find your packs folder. Open a terminal and run `kwezt-games console folder`.
   You should see a path such as `/home/you/.local/share/kwezt/consoles`.
2. Copy `games/console-pack-template.json` into that folder and rename it after the game, for
   example `dishonored.json`.
3. Open it in a text editor and fill in the fields from section 3. Save.
4. Run `kwezt-games console list`. You should see your game with its boons. If the file has a
   mistake you see `Skipped console pack dishonored.json: ...` with the reason; fix it and run the
   command again.
5. Run `kwezt-games console check`. You should see `Typing into games: ready.` and your game as
   `installed` (or `not found in Steam` for non-Steam games, which is fine).
6. Try it: start the game, load a save, then in a terminal run
   `kwezt-games console buy <boon id>` and switch to the game within 5 seconds. You should see the
   console open, the command typed and the console close, and in the terminal
   `Boon typed: ... -<cost> Favor`. (It needs enough Favor.)
7. With `kwezt-games start` running, the boons also appear in the app's Shop under "In your games",
   on the computer and the phone.

## 5. Add a game to Kwezt for everyone (a starter pack)

Starter packs ship inside the program, so `kwezt-games console add <name>` can install them.

1. Put the JSON file in `core/packs/console/<name>.json` (`<name>` is short, lower case, e.g.
   `dishonored`).
2. In `core/src/consolepack.rs`, add one line to `BUILT_IN` and raise the count in the three places
   that hold it (`BUILT_IN`, `STARTERS` and the `names` array; the compiler points at any you miss):
   ```rust
   ("dishonored", include_str!("../packs/console/dishonored.json")),
   ```
3. Run `cargo test` in `core/`. The test `starters_are_valid_and_listed_in_the_shop` loads and
   checks every starter; it fails with the pack's name if something is wrong.
4. Add the game to the table in section 8 of this file, saying whether it was tried in the real
   game.

## 6. How typing works on Linux and Windows

The code is in `core/src/bin/games/console.rs` (typing) and `core/src/consolepack.rs` (the pack
format, checks and starters). The waiting and claiming is in `core/src/bin/games/shop.rs`
(`apply_console`).

**When it types.** Every 3 seconds the helper looks for bought, unclaimed console boons. For each:
the game's program must be running, its window must be in front (`xdotool getactivewindow
getwindowpid` on Linux, `GetForegroundWindow` on Windows), the session must allow typing, and the
game folder must have no anti-cheat. Otherwise the boon waits, and the helper says why once.

**Linux (X11).** `xdotool key` opens and closes the console, `xdotool type` types each line, then
`xdotool key Return`. The key left of 1 is looked up with `xmodmap -pke` (key code 49) so its name
matches your keyboard layout. Wayland sessions cannot type into other windows, so Kwezt asks you to
use the normal X11 session ("Cinnamon" rather than "Cinnamon on Wayland" on Linux Mint).

**Windows.** A small PowerShell script calls `SendInput`. Keys are sent as scan codes (the physical
key). Console text is sent as Unicode characters. Cheat codes are sent as scan codes letter by
letter (US positions), because old games such as GTA III read the keyboard directly and ignore
Unicode text.

**Paying.** A boon bought in the Shop is paid at purchase and claimed (`item_redeemed`) once typed.
`kwezt-games console buy` pays only after typing worked.

## 7. Safety rules every pack follows

* Single player only. A Steam game whose folder holds EasyAntiCheat, BattlEye, Vanguard, XIGNCODE
  or nProtect GameGuard is refused, whatever the pack says.
* Nothing is typed unless the game is the window in front, so Kwezt never types into a chat, a
  browser or a document.
* Keys come from the fixed list in section 3.
* Commands give things; packs never delete saves, items or progress.
* Favor comes only from tasks and habits. Packs spend Favor; they never earn it.

## 8. The games that ship today

"Tried" means tested in the real game. Packs not tried yet use commands from public cheat lists
and may need a fix; please report what happens.

| Starter name | Game | Kind | Before first use | Tried |
| --- | --- | --- | --- | --- |
| `skyrim` | Skyrim Special Edition | console (`~`) | nothing | not yet |
| `fallout4` | Fallout 4 | console (`~`) | nothing | not yet |
| `falloutnv` | Fallout: New Vegas | console (`~`) | nothing | not yet |
| `fallout3` | Fallout 3 | console (`~`) | nothing | not yet |
| `oblivion` | Oblivion (original) | console (`~`) | nothing | not yet |
| `oblivionremastered` | Oblivion Remastered | console (`~`) | nothing | not yet |
| `morrowind` | Morrowind / OpenMW | console (`~`) | nothing | not yet |
| `hl2` | Half-Life 2 | console (`~`) | console on in options | not yet |
| `gothic1` | Gothic | console (F2) | type MARVIN in the status screen (B), each game start | not yet |
| `gothic2` | Gothic II / Night of the Raven | console (F2) | type MARVIN while walking, each game start | not yet |
| `gothic3` | Gothic 3 | console (`~`) | `TestMode=true` in `ini/ge3.ini` | not yet |
| `valheim` | Valheim | console (F5) | type `devcommands` in the console, each game start | not yet |
| `subnautica` | Subnautica | console (Shift+Enter) | console enabled | not yet |
| `bannerlord` | Mount & Blade II: Bannerlord | console (Alt+`~`) | `cheat_mode = 1` in `engine_config.txt` | not yet |
| `gta3` | GTA III (classic) | cheat codes | nothing | not yet |
| `gtavc` | GTA: Vice City (classic) | cheat codes | nothing | not yet |
| `gtasa` | GTA: San Andreas (classic) | cheat codes | nothing | not yet |
| `doom` | Doom, Doom II, Final Doom (GZDoom and other source ports) | cheat codes | not on Nightmare | not yet |
| `witcher3` | The Witcher 3 | console (`~`) | Debug Console Enabler mod or one ini line | not yet |
| `cyberpunk` | Cyberpunk 2077 | console (Cyber Engine Tweaks) | install CET, bind its key to the key left of 1 | not yet |

Install them with `kwezt-games console add <name>`, or all at once with `kwezt-games console add all`.

Looked at and **not** possible as a pack: Dying Light (no console), 7 Days to Die (ships with
EasyAntiCheat), Kingdom Come: Deliverance (needs a cheat mod first), Dishonored (console needs
unofficial patching), Kenshi and Mount & Blade: Warband (cheats are hotkeys in menus, not typed).

## 9. Troubleshooting

| You see | Do this |
| --- | --- |
| "this is a Wayland session" | Log out, pick the X11 session at the log-in screen, log in again. |
| "xdotool is missing" | `sudo apt install xdotool` |
| "... is not the window in front" | Click into the game, close its menus. The boon is typed as soon as the game is in front. |
| "... has EasyAntiCheat" | Nothing to do: Kwezt never touches anti-cheat games. |
| The console opens but nothing happens | Raise `delay_ms` to 300 or 400 in the pack. Check the note: some games need a switch first. |
| The console does not open | Check the game's console key in its settings and set `console.open` to it. |
| A cheat code does nothing | Make sure you are in the game (not a menu). On Windows with a non-US layout, codes are sent by US key positions, which is what these old games expect. |

## 10. Other pack kinds

* **RetroArch boons** (`boons/` folder, `kwezt-games find`): a wizard finds the memory address of a
  value (lives, coins) by watching it change, then saves a boon. See `games/README.md`.
* **Log watchers** (`logs/` folder, `kwezt-games logs`): read a game's log file and turn lines into
  banners or bounties. See `games/README.md`.
* **Mod bridges**: see the next section.

## 11. Mod bridges: games with a mod loader

Some games have no console but a mod loader. There a small **Kwezt mod inside the game** gives the
boons. Kwezt and the mod talk through two plain files in a folder the mod may use (a Luanti world,
Balatro's save folder):

```
 Kwezt writes  kwezt_boons.json   {"version":1,"game":"Luanti","boons":[{"ticket":"buy1","boon":"diamonds","name":"5 diamonds"}]}
 mod appends   kwezt_claims.txt   buy1
 Kwezt writes  kwezt_state.json   {"version":1,"game":"Luanti","updated_ms":...,"favor":120,"debt":0,"level":4,...}
```

`kwezt_state.json` is optional for a mod: it holds what Kwezt's HUD shows (Favor, Debt, debt limit,
`locked` reason or null, level and XP, `combo`, `momentum`, `double`, `bounty`, and `tasks`: up to 3
of today's quests with `title`, `urgency`, `time`). It is rewritten every minute and whenever the
ledger changes, so a mod should hide it when `updated_ms` is older than about 3 minutes (Kwezt is
not running). Mods only read it: nothing a mod does may earn Kwezt Favor.

1. A boon bought in the Shop gets a **ticket** (the purchase's id). While `kwezt-games start` runs,
   every 3 seconds Kwezt writes all unclaimed tickets of that game into `kwezt_boons.json`.
2. The mod reads the file, gives each ticket it has not given yet (what `diamonds` means is up to
   the mod), remembers the ticket so it never gives it twice, and appends it to
   `kwezt_claims.txt`.
3. Kwezt reads the claims, marks those boons claimed (`item_redeemed`) and rewrites the boons file
   without them.

Kwezt's side is the same for every game (`core/src/bridge.rs`, `core/src/bin/games/bridge.rs`,
`ShopBoons::apply_bridge`). A bridge pack lists the game, the folder and the boons with prices
(`core/packs/bridge/<name>.json`). The mods live in `games/mods/<name>/`, each with a README
(install and test steps). `games/bridge_test.sh` runs the whole loop, with the Lua mods running
against a small fake of each game's API.

Commands: `kwezt-games bridge add <name> [folder]`, `bridge list`, `bridge check`, `bridge folder`.

| Starter | Mod | Folder |
| --- | --- | --- |
| `luanti` | `games/mods/luanti/kwezt_bridge` | the world folder |
| `balatro` | `games/mods/balatro/Kwezt` | Balatro's save folder (found by itself) |
| `minecraft` | Vowkeeper 1.12.0+ (Fabric, TripleStandart/Vowkeeper, `KweztLink.java`, steps in its `KWEZT.md`) | `<game folder>/kwezt`, found by itself for the usual launcher |

**Write a bridge mod for another game** (in whatever language its mod loader uses):

1. Find a folder the mod may read and write (the save folder or world folder).
2. Every few seconds while playing: read `kwezt_boons.json`; for each entry whose `ticket` you have
   not given yet, give the boon named by `boon`. If it cannot be given now (wrong screen, full
   inventory), skip it; it stays in the file and you try again later.
3. After giving: store the ticket (mod storage or a small file) and append `ticket + "\n"` to
   `kwezt_claims.txt`. If a ticket you already gave is still in the file, append it again (Kwezt
   may have missed the claim).
4. Single player only: do nothing on servers.
5. Add `core/packs/bridge/<name>.json` with the same boon ids, names and costs, add it to
   `BUILT_IN` and `STARTERS` in `core/src/bridge.rs`, and put the mod in `games/mods/<name>/` with a
   README. Add a fake-API stub test like `games/mods/luanti/test_stub.lua` when the mod is Lua.

## 12. Every game picked so far, by effort

From the survey of 2026-12-04. Lowest effort first.

| Effort | Game | Route | State |
| --- | --- | --- | --- |
| 1, pack only | 18 games in section 8 | console or cheat-code pack | shipped in 0.20.1 |
| 1, pack + switch | The Witcher 3, Cyberpunk 2077 | console pack (console mod / CET) | shipped in 0.21.1 |
| 2, Lua mod | Luanti, Balatro | mod bridge | shipped in 0.21.1 |
| 2, Lua mod | Hades / Hades II | mod bridge (Lua mod loader) | next |
| 3, existing Taskbound mod | Minecraft (Vowkeeper) | Vowkeeper 1.12.0 reads the bridge files, shows Kwezt's state | shipped in 0.22.1 |
| 3, existing Taskbound mod | Oathbound (Luanti / Mineclonia), Taskbound (Vintage Story) | same files as Vowkeeper | needs those repositories added to the project |
| 3, C# / Java mod | Stardew Valley (SMAPI), Terraria (tModLoader), Inscryption, Valheim, Hollow Knight (BepInEx), Slay the Spire | mod bridge | later: needs the game's files to build, so each is tested on your computer |
| 4, unclear | Darkest Dungeon, Baldur's Gate 3 (Script Extender), Kingdom Come II, S.T.A.L.K.E.R. 2, Hogwarts Legacy, Gothic Remake, Hytale | needs checking (console unlockers or mod APIs vary) | later |
| never | 7 Days to Die (EasyAntiCheat), No Man's Sky (online), Palworld (anti-cheat), Dying Light, Dishonored, Kingdom Come 1, Kenshi, Warband | | rule or no way in |
