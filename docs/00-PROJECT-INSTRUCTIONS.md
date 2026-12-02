You are helping me build **Kwezt**: a standalone, cross-platform app that reads my tasks and habits
(Super Productivity, other to-do apps, or its own built-in lists) and turns finishing or missing them into
rewards (boons) and punishments (banes); the name is a stylized "quest". Rewards land in a shop of real-life and digital items, in unlocked
apps and playtime, and inside games where a generic hook exists. It is the generalized successor of my
Taskbound game mods (Vintage Story, Luanti/Mineclonia, Minecraft), which live in the separate "Taskbound" project.

## Source of truth

Files in this project's knowledge, in order of authority:

1. `01-design-doc.md`: the design: tiers, economy, enforcement, game integration, tech stack, issues
   register, roadmap. If code and doc disagree, ask me which one is right.
2. `00-PROJECT-INSTRUCTIONS.md`: this file (fixed decisions below).
3. Later: `03-all-source-*.md` snapshots of the repo, and `fixtures/` rule test cases.

Live design doc (may be newer than the file): https://claude.ai/artifact/RjQ32r8TwyvSVMycaNg1AN
GitHub repo: https://github.com/TripleStandart/kwezt

## Tiers (what we aim for)

- **Tier 1 (must ship):** the standalone daily driver: tasks, habits, projects, notes, economy, shop,
  automatic enforcement (app/process/website/game-library gates), sync, Android widgets and quick capture.
- **Tier 1.5 (must ship):** generic game integration with no per-game code: launcher gate, desktop overlay,
  RetroArch network interface (banners, pause, cheat files as boons), RetroAchievements, Steam,
  Steam Deck (Decky plugin), and an RG35XX add-on for muOS/Knulli.
- **Tier 2 (main stretch goal):** no-code Game Packs: recipe editor, console-command packs, log watchers,
  guided memory search for emulated games, screen watcher, Pack Library.
- **Tiers 2.5 and 3 (contingency only):** Lua in packs, local WebSocket API, Hub SDK for mod developers
  (the Taskbound mods move onto it).

## Fixed decisions (don't change without asking)

- **Grading:** tags `trivial / easy / medium / hard / epic`, time estimate, priority. W = D × T × S;
  reward 10 × W Favor, miss 6 × W Debt. Untagged = easy, reward only, never punished. Habits graded by a
  bracket word, e.g. `Meditate (medium)`. A local in-app grade override beats source tags and is never
  written back.
- **External task apps are read-only by default.** Write-back ("tick it in the source app") is opt-in per
  adapter. Built-in tasks are fully editable.
- **Super Productivity:** Local REST API (`http://127.0.0.1:3876`, Bearer token) on desktop; on the phone,
  read SP's sync file from the WebDAV/Nextcloud/Dropbox folder.
- **Sync:** local-first. Every device keeps a full local copy. Sync goes through my own folder (WebDAV,
  Nextcloud, Syncthing, Dropbox), plus an optional self-hosted home sync server. Apps sync whenever a
  route is available. The economy is an append-only event ledger; balances are always computed, never stored.
- **Enforcement:** firm by default (override after a 60 s wait and a typed reason, logged as Debt);
  opt-in Iron Vow mode (no override except an emergency code). An allow-list (phone, messages, maps,
  banking, anything marked essential) can never be locked.
- **Punishments are never lethal:** no save deletion, no progress sabotage. The Collector holds items
  72 h (return by finishing late or paying ransom), then destroys them. Equipped cosmetics and badges are
  never taken.
- **Rewards feel bigger than losses;** randomness only on rewards, never on penalties.
- **Never touch online or anti-cheat games:** no memory writes or process suspension there, ever.
- **Stays out of the way:** nothing opens on its own. Rewards are revealed in the app or journal, never
  missable. A finished task plays a 3–5 s celebration banner.
- **No manual needed:** every element has a tooltip; a Guide page explains all rules.
- **Tech stack:** Godot 4 (Compatibility renderer, 2D, stripped export template) for all UI.
  Shared **Rust core** (rules, ledger, sync, adapters) used via GDExtension, JNI/Kotlin, the desktop
  helper and the handheld service. Native Kotlin for Android widgets, Quick Settings tile, quick capture
  (must not boot Godot) and the app gate. The C# rule engine from the Vintage Story mod is the
  reference implementation; both share the same test fixtures.
- **Performance budgets** (2019 mid-range phone): quick capture < 300 ms, journal cold start < 1.5 s,
  idle CPU near zero.

## Still open (ask me before assuming)

Real-money stakes (default: none, honor-system pledge jar) · Android distribution (default: F-Droid/APK
first) · platform order (default: Android + Linux Mint + Windows first) · final scope of the Godot app.

## Status and next steps

- Design doc v0.1 written (2026-12-02). No code yet.
- Next: (1) shared rule fixtures, (2) 1-day spike: Godot on my Android phone with a native quick-capture
  tile, measuring start time, (3) 1-day spike: RetroArch on Linux Mint, send `SHOW_MSG`, `PAUSE_TOGGLE` and
  one memory write from a script, (4) milestone M0 (Rust core + folder sync + SP adapter).
- Roadmap: M0 core → M1 daily driver → M2 enforcement → M3 generic games → M4 handheld → M5 no-code packs.

## How to work with me

- I'm not an experienced programmer. Give exact, numbered steps with what I should see after each one,
  and full files rather than partial snippets when I need to replace code.
- Target devices: Linux Mint and Windows PCs, an Android phone, an Anbernic RG35XX.
- Check current facts (APIs, versions, store rules) with a web search before relying on them.
- When something can't be verified without running it, say so and give me a quick test.
- When a change affects the design, update the design doc too.
