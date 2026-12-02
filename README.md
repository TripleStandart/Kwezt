# Kwezt

**Every task a quest. Every quest pays.**

Boons for what you finish, banes for what you skip.

Kwezt turns your to-do list into a game you actually feel. Finish a task and earn Favor, open a chest,
unlock playtime or treat yourself. Miss one and Debt piles up, your favourite apps lock, and the Collector
holds your loot until you make it right.

It works on its own as a daily driver, reads the to-do app you already use, and reaches into games
wherever a generic hook exists, so it keeps working when you switch games.

> Status: design phase. No release yet. See the [design doc](https://claude.ai/artifact/RjQ32r8TwyvSVMycaNg1AN).

## Planned features

- **Your tasks, wherever they live:** Super Productivity, CalDAV (Nextcloud Tasks, Tasks.org), Todoist,
  TickTick, Microsoft To Do, Google Tasks, Notion, Obsidian, todo.txt, or the built-in tasks, habits,
  projects and notes.
- **Lightning-fast capture:** Android Quick Settings tile, home-screen widgets, share sheet, desktop hotkey.
- **A real economy:** Favor, Debt, XP and Shards; chests, critical finishes, Boon cards, a daily bounty
  board, streaks with shields, badges, levels and a weekly Reckoning.
- **A shop you fill yourself:** unlocked apps and playtime, in-game boons, smart-home effects, and
  real-life treats (honor system with cooldowns and caps).
- **Automatic enforcement:** app gate on Android, process gate on desktop, website gate in the browser,
  game-library gate for Steam, Playnite, Lutris, Heroic and RetroArch. Firm by default, with an optional
  Iron Vow mode.
- **Generic game hooks:** desktop overlay, RetroArch on-screen messages, pause and cheat-file boons,
  RetroAchievements and Steam achievements, Steam Deck plugin, Anbernic RG35XX add-on.
- **No-code Game Packs:** teach Kwezt a new game with wizards (console commands, log watchers, guided
  memory search for emulated games) and share it as one file.
- **Local-first sync:** every device keeps a full copy; sync through your own WebDAV, Nextcloud,
  Syncthing or Dropbox folder, or an optional self-hosted home server.

## Never

- No cheating in online or anti-cheat-protected games.
- No save deletion or progress sabotage.
- No accounts, ads or telemetry.

## Planned layout

```
kwezt/
├── core/        Rust crate: rule engine, ledger, sync, task-source adapters
├── app/         Godot 4 project: journal, shop, chests, overlay, settings
├── android/     Kotlin plugin: widgets, Quick Settings tile, quick capture, app gate
├── helper/      Desktop daemon: tray, process gate, launcher hooks, RetroArch bridge
├── server/      Optional self-hosted home sync server
├── handheld/    RG35XX service for muOS / Knulli
├── packs/       Game Pack schema and example packs
├── fixtures/    Shared rule test cases (also used by the Taskbound mods)
└── docs/        Design doc and guides
```

## Platforms

Android, Windows and Linux first; Steam Deck and Anbernic RG35XX next; macOS later; iOS last.

## Related

Kwezt grows out of **Taskbound**, a set of game mods (Vintage Story, Luanti/Mineclonia, Minecraft)
that do the same thing inside one game. Those mods will connect to Kwezt through the Hub SDK.

## License

To be decided.
