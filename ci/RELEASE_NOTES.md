Kwezt turns your tasks and habits into rewards. Install the APK on Android, or download the
Linux or Windows build and run it. Test steps for each release are in the project's tests folder.

**New in 0.22.1:** your Minecraft mod talks to Kwezt.
- **Minecraft (Vowkeeper 1.12.0)** gets Kwezt shop boons: 5 diamonds, 16 iron, 16 bread, 32 torches,
  a golden apple, XP bottles or full health, delivered in single-player worlds within seconds.
  Run `kwezt-games bridge add minecraft` once (steps in Vowkeeper's KWEZT.md).
- Game mods can now show your Kwezt numbers: `kwezt-games start` writes `kwezt_state.json`
  (Favor, Debt, level, buffs, next quest) next to each mod's boons file. Vowkeeper shows it as a
  line above the hotbar. Nothing earned in a game turns into Kwezt Favor.

**New in 0.21.2:** a tidier app on every platform.
- Every tab and the top bar are now Godot scenes, so a Godot developer can rearrange them in the
  editor (new reusable pieces: habit row, stat, badge tile, chest button).
- Habits show a tick icon when done; Shop edit and add buttons use icons.
- On a computer the app stays a readable column in a wide or maximised window, can't be squeezed
  too small, and the Windows build has the Kwezt chest icon.

**New in 0.21.1:** boons for games with mods.
- **Luanti and Balatro** get boons through a small Kwezt mod inside the game (Luanti: diamonds,
  iron, bread, torches, full health; Balatro: $10, +1 hand, +1 discard, a Joker, a Tarot card).
  Install steps are in `games/mods/luanti/README.md` and `games/mods/balatro/README.md`, then run
  `kwezt-games bridge add luanti <world folder>` or `kwezt-games bridge add balatro`.
- **The Witcher 3** (crowns, experience, health) and **Cyberpunk 2077** (eddies, MaxDoc, ammo)
  as console packs, after a one-time console switch.
- One "bridge" for all mods: any game mod can now claim shop boons by reading one file and writing
  one line. `games/PACKS.md` explains how, and ranks every game you picked by effort.

**New in 0.20.1:** 13 more games get boons, picked from your survey.
- **Console packs:** Gothic, Gothic II, Gothic 3, Morrowind (also OpenMW), Fallout 3, Oblivion
  Remastered, Valheim, Subnautica and Mount & Blade II: Bannerlord.
- **Cheat-code packs (new kind, no console needed):** GTA III, Vice City and San Andreas (classic
  versions) and Doom / Doom II in GZDoom and other source ports. Kwezt types the game's own cheat
  code while the game is in front.
- Some games need a switch once (Gothic: type MARVIN; Valheim: `devcommands`; Gothic 3 and
  Bannerlord: one ini line). `kwezt-games console add <name>` tells you which.
- Works on German keyboards: Kwezt presses the key left of 1, whatever it is labelled.
- New guide `games/PACKS.md`: how game support works and how to add any game with one small file.

**New in 0.19.1:** boons for Steam games, with no trainers or memory editing.
- Many single-player games have their own console. Kwezt uses it like you would: when a boon is
  bought, it opens the console, types the game's own command and closes it, but only while that
  game is the window in front.
- Starter packs: **Skyrim Special Edition** (gold, lockpicks, full health/magicka/stamina, carry
  weight), **Fallout 4** (caps, Stimpaks, bobby pins, health), **Fallout New Vegas** (caps,
  Stimpaks, health), **Oblivion** (gold, lockpicks) and **Half-Life 2** (health kits, ammo).
  Add them with `kwezt-games console add all`. They then show up in the Shop under
  "In your games", so you can buy them on your phone too.
- `kwezt-games console buy gold` buys and types a boon right away (switch to the game within 5 s).
  `kwezt-games console check` says whether everything is ready.
- Safety: games with an anti-cheat folder (EasyAntiCheat, BattlEye and others) are refused, and
  packs are for single-player games only.
- Linux needs `xdotool` (`sudo apt install xdotool`) and the normal X11 session (Linux Mint's
  default), not Wayland. On Windows it uses the system's own key input (not tested on a real game yet).

**New in 0.18.1:** games and Kwezt are more connected.
- **Make boons for any retro game, no code.** Start a game in RetroArch, then run
  `kwezt-games find` in a terminal. Kwezt asks what to change (lives, coins, health) and what number
  you see. You play until it changes and type the new number. After a few rounds it has found the
  spot, tries your boon value (after asking you) and saves it as a boon.
- **Buy game boons in the shop, even on your phone.** Every boon now shows up in the app's Shop
  under "In your games". Buy it anywhere. The next time that game runs in RetroArch with Kwezt in
  the background on your computer, the boon happens in the game and the shop marks it claimed.
- **Log watchers for PC games.** `kwezt-games logs add minecraft` lets Kwezt follow Minecraft's
  log. Advancements show a banner with your next quest. When you pause the game, Kwezt tells you
  if it is a good moment to stop: games locked, playtime used up or a quest overdue. Every 5 defeats
  it suggests a breather with a quick quest. `kwezt-games logs test minecraft` shows what it would
  do with your current log. Other games can be added as a small JSON file using plain-text patterns.
- **Icons** in the overlay banners and the HUD.
- **Fixed:** plain banners on the desktop (like "Locked! Steam cannot start") showed an empty box.
  They show their text now.

**New in 0.18.0: break bad habits and get rewarded.** On **Habits**, tap **Break one**: **Quit**
(aim for zero from today) or **Cut down** (log for 14 days, then a limit 10 % under your usual that
tightens as you succeed). Every clean day pays Favor and drops a chest, and quitting completely pays
double. **Resisted an urge** pays right away (up to 5 a day). 1, 3, 7, 14, 30, 60, 90, 180 and
365 clean days in a row drop bigger chests. Slips are logged honestly and never crushing: a slip only
ends that day's reward, half your streak stays and your best run is kept. Debt only if you switch it
on for that habit. Each card shows clean time or today's limit, streak, best run, urges beaten, the
next milestone and the last 4 weeks. Two new badges: Breaking free and Urge surfer.

**In 0.17.2:** a nicer look and phone-friendly scrolling. The app has its own font
(Nunito), cards with soft shadows and buttons that look pressable, in every look. Scrolling works
like other phone apps: a moving finger only scrolls, so text boxes no longer open the keyboard and
sliders no longer jump while you scroll. Only a still tap clicks, ticks or opens the keyboard, a
slider moves only when you drag sideways, and a quick swipe keeps scrolling for a moment. At the
biggest text size nothing runs off the right edge any more: long tick-box texts wrap. Today,
Calendar and Tasks are now Godot scenes made of reusable pieces (card, task row, event row), so
they can be redesigned in the Godot editor. Menus and pop-ups use your look, and so does quick capture on the phone
(colours, rounding and text size from More → App look). Tabs, buttons and task rows now have
small icons that follow your look's colours.

**In 0.17.1:** the always-on game HUD now shows your buffs.
- **BUFFS** lists today's **Bounty** task (+50 %), your running **Combo** (how much the next task
  adds and how many minutes are left to keep it going), and your **Momentum** and **Double** cards.
- The bottom of the HUD shows your **level**, its title and an XP bar to the next level.
- Turn the HUD on with `kwezt-games hud on` (it stays on top of games; clicks pass through it).

**In 0.17.0:** habits you do several times a day, a habit heatmap, and focus flows.
- **Several times a day.** In the habit editor pick **Times per day** (for example 3× for water). The
  habit's button counts up (+ 1/3, 2/3, 3/3) in the app and on the habits widget; each time pays
  Favor, and the day counts for the streak once all are done.
- **Habit heatmap.** The top of the **Habits** tab shows 12 weeks of habit check-ins (brighter = more
  of your habits done that day), and each habit shows its last 4 weeks as small squares (gold =
  done, dim = partly, dark = missed).
- **Focus flows.** The Focus tab has a ring that fills as the round goes, dots for the rounds of the
  flow, and **Timer settings**: focus, break and long-break minutes, rounds per flow, whether breaks
  and rounds start by themselves, and presets (Classic 25/5, Short 15/3, Deep 50/10, Long 90/20).
  After the last round a flow is complete: a banner, then the long break, and a button to tick off
  the task you focused on (Favor still only comes from finishing tasks).

**In 0.16.0: rewards you can feel.** Finishing a task now opens a big pop-up: the Favor
counts up, confetti bursts, a chime plays and the phone buzzes. Every finish drops a **chest**
(common, rare, epic, legendary; bigger tasks drop better ones) with Favor, **Shards** and sometimes a
**Boon card** (Momentum, Double up, Pardon, Coupon). **Buffs** show as chips on your tasks: today's
**Bounty** +50 %, **Combo** +10 % per task within 2 hours, **Early** +10 %, **Focused** +20 % after a
focus round. **Levels** from XP (each level drops a chest), 15 **badges** in bronze, silver and gold.
New **Shop** tab: open chests, play cards, your own real-life rewards with prices (edit, add, delete),
game time, in-game gifts, and cosmetics for Shards (celebration effects, sounds, titles, level
frames). Bought rewards wait under "Your rewards" until you tap **Enjoyed**. **The Collector** holds
your newest unenjoyed reward for 72 h when you miss a graded task: finish it late or pay a ransom.
New **Progress** tab: level, this week's grade, streaks, a 6-month heatmap, Favor per week and the
trophy case. After updating you get a chest for every level you already reached.

**In 0.14.1:** a real game lock, a block list for any program, and an always-on HUD.
- **No more override.** When games are locked (Debt at 100, or no playtime in playtime mode) they stay
  locked: finish quests or pay off Debt to get back in.
- **Block list.** `kwezt-games block scan` finds Steam, every Steam game and every app whose launcher says
  it is a game. Nothing is blocked until you say so. While games are locked, programs on the list are
  closed the moment they start, Steam itself too if it is on the list. A game that is already running
  when the lock begins is never closed (no lost progress); you get a reminder every 5 minutes instead.
- **Kwezt in the background.** `kwezt-games start` runs it (banners, the block list, the HUD);
  `kwezt-games autostart on` starts it at every log-in (Linux and Windows).
- **HUD.** `kwezt-games hud on` keeps a small panel in the top-right corner, always on top and
  click-through: your Favor and Debt, a bar showing how close the game lock is, whether games are
  locked, and your three most urgent tasks.
Steps under "Game lock, block list and HUD" below.

**In 0.14.0:** task reminders arrive when you set them after midnight. Kwezt's day runs
until 04:00, so at 00:30 "today" still means the evening before, and a reminder for "today 00:40"
was placed a whole day in the past and never went off (on the phone and on the computer). Times
before 04:00 now belong to the night after that day, the task editor says so ("the night after
that day"), and the phone schedules each reminder by its local clock time.

**In 0.13.1:** pick how Kwezt looks. **More → App look** has ready-made looks (Kwezt Night,
Daylight, Ember, Ocean), colour pickers, corner rounding, border width and text size, and **Save
look** keeps your own looks under a name. **More → Widget look** (phone) is fixed: the names no
longer show as a column of single letters, the border width can now be set (0 = none), and **Match
app** gives the widgets the app's colours. The app also draws fewer frames while you are not
touching it and almost none in the background, to save battery and CPU. The Focus tab is now a Godot scene
(first screen moved, so the layout can be edited in the Godot editor).

**In 0.13.0:** habit streaks pay a bonus. From day 8 of a streak, each day pays 2 % more
Favor, up to +50 % at day 32 (the approved habit rule). The Habits tab shows what today pays, and
the banner says "🔥 11-day streak! +22 Favor (streak bonus +8 %)".

**In 0.12.1:** games run smoother, rewards feel better, and all Steam games can be gated at once. The desktop overlay no longer keeps
an invisible window over your whole screen (that can slow games down); a banner window now appears
only for the few seconds it shows. Finished quests pop in with sparkles, the Favor counting up and a
soft chime; Debt banners stay plain. The game watcher also stopped re-reading your whole history every
second. New `kwezt-games gate check` tells you whether a gated game would start right now and why, and
`kwezt-games gate mode playtime` makes gated games need playtime bought with Favor. With Steam closed,
`kwezt-games gate steam on` puts the gate in front of every installed Steam game in one go (and
`gate steam off` takes it away again), so you no longer paste a launch option into each game. Steps under
"Desktop overlay" and "Launcher gate with Steam" below.

**In 0.12.0:** a **Kwezt habits** widget for the phone's home screen. It lists today's
habits with their streaks (🔥) and "2/4 today" in the title. Tap a habit to tick it off right
there, without opening Kwezt: you get the same Favor as in the app and a short "+20 Favor" note.
Steps under "Habits widget (0.12.0)" below. The app also starts a little faster: it reads your
task list once per change instead of once per question, and hands reminders and the widget data
to the phone only after the first screen is drawn.

**In 0.11.0:** reminders you can rely on, your own views, and tags.
- **Task reminders on the phone arrive on time.** Android 14 and newer hold back exact alarms for
  newly installed apps, so task reminders came late or not at all. Kwezt now has the alarm
  permission that reminder and calendar apps get. **More → Reminders** says whether reminders can
  reach you, has a **Fix it** button when they can't, and **Send a test in 10 s**.
- **Reminders on the computer.** While the app is open, reminders show as desktop notifications.
  Tick **Also when Kwezt is closed** under **More → Reminders** and a tiny helper (`kwezt-cli`,
  now included next to the app) keeps showing them after every login.
- **Hour and minute boxes** in the editor: type the time, drag a box up or down (the further you
  drag, the faster it goes), scroll with the mouse wheel or tap ▲ ▼. Going past :59 moves on to
  the next hour. Quick buttons :00 :15 :30 :45 are next to it.
- **Tags and projects in the editor**, and a row of tag chips on **Tasks** to filter with one tap.
- **Your own views** on **Tasks**: tap **＋ View** and pick tags, projects, difficulty,
  importance, dates or habits to show, then the order and the groups (by project, tag, day,
  importance, difficulty or urgency). Views sync to your other devices.
- **Switch tabs off** you don't use under **More → Screens** (syncs too).
- **Kwezt tasks in your phone calendar** (opt-in): **More → Phone calendar → Put my Kwezt tasks
  in the phone calendar**. Kwezt keeps its own calendar "Kwezt tasks" and never changes your
  other calendars. Switching it off removes that calendar again.
Steps under "Reminders, views and tags (0.11.0)" below.

**In 0.10.0:** pair and sync from the computer app too. **More → Your devices** now works in
the Linux and Windows app as well as on the phone. You can show a code, join with a code, tap Sync
now and see your devices. The app uses the same profile as the `kwezt` command, so devices you
paired there show up at once. New **Sync on its own** choice on both: Off, or every 5 min (computer
only), 15 min, 30 min, 1 hour or 3 hours. While the app is open, changes go out within seconds
anyway. To keep a computer syncing while the app is closed, run `kwezt lan install` once. It
starts hidden after every login, and `kwezt lan uninstall` turns it off. Steps in "Pair and sync
from the apps" below.

**In 0.9.3:** the phone's "Your devices" card works. On Android it only showed "use the kwezt
command" with no Join field and no code, because the app could not see its own Android helper. The
same fault kept the phone from handing reminders and the week to the widgets, from showing the
**Phone calendar** switch and widget style options, and from moving quick-capture notes into your
tasks. All of these work again.

**In 0.9.2:** fixes the 0.9.0 start screen. With the box at the top empty, the hint text no
longer runs down the left edge one letter per line and hides the tabs. A new automatic check opens
every screen at phone and desktop size and fails the build if anything squeezes like that again.

**In 0.9.1:** games no longer pay Favor. Favor only comes from your tasks and habits, so
Steam achievements and RetroAchievements unlocks earn nothing any more (the old bonus stays as a test
mode for development, off by default). Everything else about games stays: banners, the overlay, the
launcher gate, playtime and RetroArch boons you buy with Favor you earned from tasks.

**In 0.9.0:** a friendlier app. Kwezt has its own look now instead of the plain Godot style.
Tap ✎ on any task (or **⋯** next to Add) for an editor with buttons for the day, time, repeat,
reminder, difficulty, importance and length, and a **Save** button (the old "Change task" window had
none). While you type in the box at the top, each marker shows up as a coloured chip with what Kwezt
understood (red when it did not), and suggestions finish the word for you. New **Habits** tab with
streaks and daily reminders. A **Guide** (the **?** button) explains every marker with examples, and
dates can now be written day first: `@24.12`. Steps under "The new editor, habits and guide" below.

**In 0.8.0:** your phone's own calendar inside Kwezt (Android). Switch on **More → Phone calendar**
and your events (Google, Samsung, or any calendar synced to the phone) show next to your tasks on the
Today, Week and Month screens and in the Today, Up next, Week and Month widgets, each with a dot in its
calendar's colour. Kwezt only reads your calendar and never changes it. Tap **+** on an event to turn it
into a Kwezt task that earns Favor. A tall Month widget now also lists today's tasks and events under the
calendar. Steps under "Phone calendar (Android)" below.

**In 0.7.1:** the phone syncs too. The Android app now has a "Your devices" card: type the
code from `kwezt pair` on your computer to join, or show a code for another device. While the
app is open it syncs within seconds; in the background it syncs about every 15 minutes on Wi-Fi
and right after a quick capture. Tasks you quick-capture on the phone appear in `kwezt list` on
your computer. Steps in "Sync your phone" below.

**In 0.7.0:** the app is now a real to-do app, and the phone gets calendar widgets and reminders.
The app has Today, Week, Month, Tasks and Focus screens, a box at the top that adds tasks with the same
markers as the command line (`Dentist @fri @14:00 ^1h #medium`), a tap to finish a task with the
celebration banner, and a 25/5 focus timer. Today puts overdue, due-today and important tasks first.
On Android there are six widgets (quick capture, Today, Up next, Week, Month, Inbox), a "Widget look"
section under More for your own colours and corner rounding, and reminders that arrive as phone
notifications even when the app is closed. Steps under "The app" and "Android widgets and reminders" below.

**In 0.6.3:** a Steam achievements bonus (removed again in 0.9.1: games never pay Favor).

**In 0.6.2:** the desktop overlay: Kwezt banners and your Favor, Debt and playtime float over
your games (windowed or borderless) without ever taking a click. Steps under "Desktop overlay" below.

**In 0.6.1:** Kwezt in RetroArch now works on Windows too (tested against real RetroArch for
Windows). (0.6.1 also added a RetroAchievements bonus, removed in 0.9.1.)

**In 0.6.0:** your devices sync with each other over the home network, no server or shared
folder needed. Pair a device once with a code (`kwezt pair` on one, `kwezt join <code>` on the
other); after that `kwezt lan` keeps them in step within seconds, and `kwezt sync` syncs once.
Everything is encrypted, and other people's Kwezt on the same network is never mixed with yours.
Steps in "Sync two computers over your network" below.

**In 0.5.0:** your own to-do list in the `kwezt` command: add and edit tasks with due days,
times and repeats, a list, day, week and month calendar views, reminders as desktop notifications,
a timer and a pomodoro timer. Steps under "Tasks, calendar and reminders" below. The app screens
for this come next.

**In 0.4.0:** the core now knows the rules for recurring tasks and habits (repeat schedules,
"N times per week" habits, streak bonuses, timed sessions, cutting down bad habits). Nothing to
try yet: the habit lists and commands that use these rules come next.

**In 0.3.2:** the launcher gate for Steam, Lutris and Heroic. Games lock when your Debt reaches
100, with an override (wait 60 s, give a reason, +20 Debt). Optional playtime vouchers: buy game time
with Favor and it counts down while you play. Steps under "Launcher gate" below.

**In 0.3.1:** Kwezt inside games, starting with RetroArch on Linux (`kwezt-games`, in the
Linux command download). Finished quests show a banner in the running game, a missed graded quest
pauses it for 10 seconds, and Favor buys boons that change the game. See "Kwezt in RetroArch" below.

**In 0.3.0:** `kwezt sp` links Super Productivity (desktop app). Tasks you finish there earn
Favor, overdue tagged tasks add Debt, and a late finish pays half and clears that Debt. Kwezt only
reads from Super Productivity; it never changes your tasks. Steps below.

**In 0.2.1:** the celebration banner now spans the screen instead of a thin strip, the
cold-start median is calculated correctly, and the app has a new simple chest icon.

**In 0.2.0:** the `kwezt` command (Linux and Windows): grade tasks, earn Favor, record misses,
spend Favor, and sync between computers through a shared folder. This is the first piece of the
real Kwezt core; the app screens will use it next.
Also since 0.1.1: Android home-screen quick-capture widget, finger scrolling.

| File | For |
| --- | --- |
| `kwezt-android.apk` | Android phone (Android 7 or newer, 64-bit; nearly every phone since 2017) |
| `kwezt-linux-x86_64.tar.gz` | Linux Mint (64-bit PC) |
| `kwezt-windows-x86_64.zip` | Windows 10/11 (64-bit PC) |
| `kwezt-cli-linux-x86_64.tar.gz` | The `kwezt` and `kwezt-games` commands for Linux Mint, plus a RetroArch test kit |
| `kwezt-overlay-linux-x86_64.tar.gz` | The desktop overlay for Linux Mint (put it next to `kwezt-games`) |
| `kwezt-overlay-windows-x86_64.zip` | The desktop overlay for Windows (put it next to `kwezt-games.exe`) |
| `kwezt-cli-windows-x86_64.zip` | The `kwezt` and `kwezt-games` commands for Windows |

### The kwezt command on Linux Mint

1. Download `kwezt-cli-linux-x86_64.tar.gz`. Open a terminal (Ctrl+Alt+T) and run:
   `cd ~/Downloads && tar -xzf kwezt-cli-linux-x86_64.tar.gz && mkdir -p ~/.local/bin && mv kwezt kwezt-games ~/.local/bin/`
2. Run `kwezt help`. *You see:* the list of commands. (If it says "command not found", log out and in once.)
3. Run `kwezt done "Fix bike #hard ~30m"`. *You see:* `Quest complete: Fix bike  +38 Favor`.
4. Run `kwezt miss "Tax return #epic"` then `kwezt balance`. *You see:* `Favor 38   Debt 30 ...`.
5. Optional sync: run `kwezt sync ~/Nextcloud/Kwezt` (any folder your sync app shares; create it first).
   On a second computer do the same with the same folder; both then show the same balance.

On Windows: unzip `kwezt-cli-windows-x86_64.zip`, open the folder, type `cmd` in the address bar,
press Enter, then use `kwezt.exe help` and the same commands. `kwezt-games.exe` works the same way with
RetroArch for Windows (run `kwezt-games.exe setup` with RetroArch closed).

### The app (Linux Mint first, then Android and Windows)

1. Download `kwezt-linux-x86_64.tar.gz`, then in a terminal run
   `cd ~/Downloads && tar -xzf kwezt-linux-x86_64.tar.gz && ./kwezt.x86_64`.
   *You see:* the Kwezt window on the Today screen. Tasks you added with the `kwezt` command are there.
2. Type `Water plants @today #easy` in the box at the top and press Enter.
   *You see:* "Water plants" under Today.
3. Tap the circle next to it. *You see:* the gold banner "Quest complete! +10 Favor", and the Favor at the
   top right goes up.
4. Open Month and tap a day. *You see:* that day's tasks under the calendar. Week shows day by day.
5. Open Focus, pick a task and tap Start focus. *You see:* a 25:00 countdown.
6. Android: install `kwezt-android.apk` over the old one, tap the Kwezt tile or widget, type a task,
   then open the app. *You see:* the task on the Tasks screen.

### Tasks, calendar and reminders (Linux Mint; needs the kwezt command from above)

1. Run `kwezt add "Dentist @fri @14:00 ^1h #medium"`.
   *You see:* `Added: Dentist  (Fri .. 14:00, reminder 1h before)  [medium] +20 / -12`.
2. Run `kwezt add "Bins out @mon *weekly #easy"`, then `kwezt week`.
   *You see:* this week day by day, with Dentist on Friday at 14:00. Try `kwezt month` too.
3. Run `kwezt add "Test reminder @18:00 ^0"`, but use a time two minutes from now instead of 18:00.
   Then run `kwezt remind install`.
   *You see:* a notification "Kwezt reminders are on", and two minutes later "Test reminder".
   Reminders keep working after you log in again; `kwezt remind uninstall` turns them off.
4. Run `kwezt pomodoro dentist 25 5 4`. *You see:* a countdown; a notification at the end of each
   round. Press Ctrl+C to stop early.
5. Run `kwezt done dentist`. *You see:* `Quest complete: Dentist  +20 Favor`.

A graded task whose day passes unfinished adds its Debt the next day; finishing it late pays half
and gives the Debt back. Untagged tasks never cost Debt. `kwezt help` lists every marker.

### Desktop overlay (Linux Mint)

Do the "kwezt command" steps above first.

1. Download `kwezt-overlay-linux-x86_64.tar.gz`, then run
   `cd ~/Downloads && tar -xzf kwezt-overlay-linux-x86_64.tar.gz && mv kwezt-overlay.x86_64 ~/.local/bin/`
   (replace the old one if you had it).
2. Run `kwezt-games overlay stop`, then `kwezt-games overlay start`. *You see:* `Overlay on. ...`.
   Nothing appears on screen, and nothing stays there.
3. Run `kwezt done "Stretch #easy"`. *You see:* within 2 seconds a banner at the top of the screen that
   pops in with sparkles: `QUEST COMPLETE`, `Stretch`, `+10 Favor` counting up, a soft chime, and your new
   total underneath. After about 4 seconds it fades and the window is gone.
4. Start a game in a window or borderless, then repeat step 3 with another task. *You see:* the banner over
   the game; the game keeps running smoothly and keeps your clicks.
5. Run `kwezt miss "Test #easy"`. *You see:* a plain red `BANE` banner (no sparkles or sound), with `+6 Debt`.
6. Run `kwezt-games overlay stop`. Optional: `kwezt-games overlay autostart on` turns it on at every log-in.
   No sound wanted? Put `{ "sound": false }` in `~/.local/share/kwezt/overlay.json`.

On Windows: unzip `kwezt-overlay-windows-x86_64.zip` into the same folder as `kwezt-games.exe`, then
double-click `KweztOverlay.exe` (it turns the overlay on and says so), and do steps 3 to 5.

### Game lock, block list and HUD (Linux Mint)

Download `kwezt-cli-linux-x86_64.tar.gz` and `kwezt-overlay-linux-x86_64.tar.gz` and unpack both into
`~/.local/bin` (replace the old files).

1. Run `kwezt-games block scan`. *You see:* a numbered list of programs that look like games (Steam,
   your Steam games, other games), each marked `[ ]`, and the question "Add all N new ones now?".
   Type `no`, then add only what you want, e.g. `kwezt-games block add 1 2` (1 is usually Steam itself).
   Any other program can be added by its name: `kwezt-games block add retroarch`.
2. Run `kwezt-games start`, then `kwezt-games hud on`. *You see:* a small dark panel in the top-right
   corner with your Favor, Debt, a green bar and "Games unlocked". Clicks go through it.
3. Run `kwezt miss "Lock test #epic ~5h !1"` twice. *You see:* the bar turns red and the panel says
   "GAMES LOCKED".
4. Start a program from the block list (for example Steam). *You see:* it closes again within about
   2 seconds, with a red "Locked!" banner and a notification saying why.
5. Run `kwezt pay 300 "lock test"`. *You see:* the panel says "Games unlocked" again, and the program
   starts normally.
6. Optional: `kwezt-games autostart on` starts all this at every log-in. `kwezt-games hud off` hides the
   panel; `kwezt-games block list` and `kwezt-games block remove 2` change the list.

### Launcher gate with Steam (Linux Mint)

Do the "kwezt command" steps above first.

Games are only checked when Steam starts them through the gate (step 2), and by default they lock only
when your Debt reaches 100: Favor does not cancel Debt. `kwezt-games gate check` tells you at any time
whether a gated game would start right now and why. The gate needs the regular Steam; the Flatpak
version of Steam (from the Software Manager's Flatpak list) cannot start programs outside its sandbox.

1. Close Steam completely (Steam menu → **Exit**). Run `kwezt-games gate steam on`. *You see:*
   `Gate added to N launch option(s) for N game(s)`. (`kwezt-games gate steam list` shows each game as
   [gated] or [free].)
2. Start Steam again. Right-click any game → **Properties**. *You see:* under Launch Options a line like
   `"/home/you/.local/bin/kwezt-games" gate -- %command%` (anything you had there before is kept).
3. Start the game from Steam. *You see:* it starts as usual (your Debt is below 100).
4. Quit the game. In a terminal run `kwezt miss "Test lock #epic ~5h !1"` twice (each adds 113 Debt).
5. Start the game again. *You see:* a Kwezt window saying games are locked, with no way around it. The game does not start.
6. Clean up: `kwezt pay 300 "gate test"`. If you do not want the gate yet: close Steam and run
   `kwezt-games gate steam off`.

Playtime vouchers (optional): run `kwezt-games gate mode playtime` (back with `gate mode debt_only`),
then `kwezt-games playtime buy 30` buys 30 minutes for 30 Favor. Gated games then need playtime, warn you
5 minutes before it runs out, and remind you when it is up.

### Kwezt in RetroArch (Linux Mint)

You need RetroArch and a Game Boy core that allows memory changes (mGBA or Gambatte).
Do the "kwezt command" steps above first.

1. Close RetroArch. In a terminal run `kwezt-games setup`. *You see:* `Turned on network commands in ...`.
2. Copy the test kit: `mkdir -p ~/.local/share/kwezt/boons && cp ~/Downloads/kwezt-test.json ~/.local/share/kwezt/boons/`
   (the kit files `kwezt-test.gb` and `kwezt-test.json` come out of the same download).
3. Start RetroArch, **Load Core** → mGBA (or Gambatte), then **Load Content** → `kwezt-test.gb`.
   *You see:* a blank Game Boy screen (it is a tiny test program).
4. In the terminal run `kwezt-games status`. *You see:* `Game: kwezt-test` and `Memory boons work`.
5. Run `kwezt-games say "Hello"`. *You see:* "Hello" at the bottom of the RetroArch window.
6. Run `kwezt-games watch` and leave that terminal open. In a second terminal run
   `kwezt done "Water plants #medium"`. *You see in RetroArch:* `Quest complete! Water plants +20 Favor`.
7. Run `kwezt miss "Gym #hard"`. *You see:* `Bane! Missed Gym +18 Debt`, and the game pauses for 10 s, then continues.
8. Run `kwezt-games peek C100 1` (*shows* `03`), then `kwezt-games buy lives`, then `kwezt-games peek C100 1`
   again. *You see:* `Boon applied`, then `09`: the "lives" went from 3 to 9 for 10 Favor.

For real games, put a boon pack (JSON) for that game in the same `boons` folder.

### Super Productivity on Linux Mint (needs the kwezt command from above)

1. Open Super Productivity, go to Settings > Misc and switch on **Enable local REST API**.
   Copy the **Access Token** shown there.
2. In a terminal run `kwezt sp connect PASTE-TOKEN-HERE`.
   *You see:* `Connected to Super Productivity: N open task(s).`
3. In Super Productivity add a task `Water plants`, give it the tag `hard`, and run `kwezt sp list`.
   *You see:* `Water plants  [hard] +30 Favor, miss -18 Debt`.
4. Tick the task done in Super Productivity, then run `kwezt sp pull`.
   *You see:* `Quest complete: Water plants  +30 Favor` and your new balance. Running it again says
   `Nothing new`, so nothing is ever paid twice.

Tasks you finished before step 2 never pay. Untagged tasks pay (as easy) but never cost Debt.
A task with a due day or deadline that passes while still open adds Debt the next day (days
start at 4 AM). If "Super Productivity did not answer" appears, Super Productivity is closed or
the REST API switch from step 1 is off.

### Habits widget (0.12.0)

1. Install `kwezt-android.apk` over the old one, open Kwezt and make sure you have a habit (Habits tab).
2. Long-press the home screen, tap **Widgets**, find **Kwezt** and drag **Kwezt habits** onto it.
   *You see:* "Habits  0/1 today" and your habit with ○ in front.
3. Tap the habit in the widget. *You see:* a short note "✓ Meditate  +20 Favor" (your habit's name
   and Favor), the ○ turns into ✓ and the streak shows 🔥1.
4. Tap it again. *You see:* "Already done today", nothing is paid twice.
5. Open Kwezt. *You see:* the habit is ticked in the Habits tab and your Favor went up.

### Reminders, views and tags (0.11.0)

On the phone:
1. Install `kwezt-android.apk` over the old one and open Kwezt. Open **More**. *You see:* a
   **Reminders** card that says "Reminders are on and arrive on time". If it shows a red line
   instead, tap **Fix it** and allow what Android asks, then come back.
2. Tap **Send a test in 10 s** and close Kwezt. *You see:* "Kwezt test reminder" about 10 seconds later.
3. Type `Test reminder @today ^0` in the box, tap **⋯**, tap **Set a time**. *You see:* two big boxes
   with the hour and minutes. Drag the minutes box up or down: it counts faster the further you drag.
   Tap it to type instead. Set a time 3 minutes from now and tap **Save**. Close Kwezt.
   *You see,* at that time: a "Test reminder" notification. (This is the one that didn't come before.)
4. Open **More → Phone calendar** and tick **Put my Kwezt tasks in the phone calendar**. Allow
   calendar access. Open your phone's calendar app. *You see:* a calendar "Kwezt tasks" with your
   dated tasks (in gold). Untick it in Kwezt again: the "Kwezt tasks" calendar disappears.

On the phone or the computer:
5. Tap ✎ on a task. Under **Tags and project**, type `garden` in "new tag" and press Enter, and
   type `Home` as the project. **Save**. Open **Tasks**. *You see:* a "Tags:" row with `#garden 1`.
   Tap it: only tasks with #garden stay. Tap it again for all.
6. Tap **＋ View**. Name it `Home`, tap **Home** under Project, **Due date** under Sort by and
   **Day** under Group by. The line at the bottom says how many tasks match. **Save**. *You see:*
   a **Home** chip next to "All tasks", with your Home tasks grouped by day. Tap the chip again
   (or **Change view**) to change or delete it.
7. Open **More → Screens** and untick **Focus**. *You see:* the Focus tab disappears. Tick it again.

On Linux or Windows:
8. Download the new `kwezt-linux-x86_64.tar.gz` (or the Windows zip) and unpack it over the old
   one. *You see:* a new file `kwezt-cli` (Windows: `kwezt-cli.exe`) next to the app.
9. Open Kwezt, **More → Reminders**, tap **Send a test now**. *You see:* a desktop notification.
10. Add `PC reminder @today ^0` with a time 2 minutes from now (⋯ → Set a time). Keep Kwezt open.
    *You see,* at that time: a desktop notification and a gold line in the box at the top.
11. Tick **Also when Kwezt is closed**. *You see:* "Kwezt reminders are on". Close Kwezt, add
    nothing, and wait for another reminder (or log out and in): it still arrives.

### The new editor, habits and guide (Android, also works on Linux and Windows)

1. Install `kwezt-android.apk` over the old one and open Kwezt. *You see:* rounded dark buttons with gold
   highlights, and the tabs Today, Calendar, Tasks, Habits, Focus, More.
2. Type `Dentist @fr` in the box at the top. *You see:* a chip "Name Dentist", and under it suggestion
   buttons such as `@fri Friday`. Tap it. *You see:* the text becomes `Dentist @fri ` and a blue chip
   says which Friday.
3. Keep typing `@14` and tap the `@14:00 time` suggestion, then type `#med` and tap `#medium`.
   Type `@blub ` (with a space). *You see:* a red chip "day not understood". Delete that word again.
4. Tap **⋯**. *You see:* the editor with Dentist, Friday, 14:00 and Medium already picked. Tap
   **1 h before** under Reminder and **Important** under Importance, then **Save**.
   *You see:* "Added: Dentist", and the line at the bottom of the editor showed the typed form.
5. Tap ✎ next to Dentist, tap **Tomorrow** and **Save**. *You see:* "Saved: Dentist" and the new day.
   (This is the bug from your screenshot: changes now save.) ✎ also has **Delete** (tap it twice).
6. Open **Habits** and tap **Meditate** under "Start with one of these". Set the time to a few minutes
   from now with the −/+ buttons, keep "At the time", and tap **Save**. *You see:* Meditate with
   "every day · at HH:MM · reminder · Streak 0". At that time a reminder notification arrives.
7. Tap the circle next to Meditate. *You see:* the gold banner, and the habit shows ✓ and "Streak 1".
8. Tap **?** at the top right. *You see:* the Guide with all markers and examples. The phone's back
   button closes it (and the editor) instead of closing Kwezt.

### Phone calendar (Android)

1. Install `kwezt-android.apk` over the old one and open Kwezt.
2. Open **More**. At the top, tick **Show phone calendar events**. Android asks to allow calendar access:
   tap **Allow**. *You see:* your phone's calendars listed with their colours, each with a tick box.
3. Untick a calendar you do not want in Kwezt (for example "Holidays").
4. Open **Today**. *You see:* today's events with a coloured stripe, mixed in time order with your tasks.
   **Week** and **Month** show them too (in Month a small ◦ marks days with events).
5. Tap **+** next to an event. *You see:* "Added: <event name>", and it becomes a task you can finish for Favor.
   Your phone calendar stays unchanged.
6. On the home screen look at the **Kwezt today**, **Kwezt up next**, **Kwezt week** and **Kwezt month** widgets.
   *You see:* the events there too, with a dot in the calendar colour.
7. Add an event in your phone's calendar app for later today. Within about a minute *you see* it appear in
   the Kwezt widgets without opening Kwezt.
8. Make the **Kwezt month** widget taller than it is wide. *You see:* today's tasks and events listed under
   the calendar.

### Android widgets and reminders

1. Install `kwezt-android.apk` over the old one (same steps as under "Android" below) and open Kwezt once.
2. Type `Test reminder @today @HH:MM ^0` in the box at the top, with a time three minutes from now
   (for example `@18:05`), and press Enter. If Android asks to allow notifications, tap **Allow**.
3. Close Kwezt. *You see,* at that time: a notification "Test reminder", even with the app closed.
   Tapping it opens Kwezt.
4. Long-press an empty spot on the home screen, tap **Widgets**, then **Kwezt**. *You see:* six widgets:
   Kwezt quick capture, Kwezt today, Kwezt up next, Kwezt week, Kwezt month and Kwezt inbox.
5. Drag **Kwezt up next** and **Kwezt month** onto the screen. *You see:* Up next lists overdue tasks first
   (in red), then today's, then important ones. Month shows the calendar with today circled and a dot on
   days that have tasks.
6. Long-press a widget and drag its edges bigger. *You see:* more rows (or bigger text on Month), and the
   quick-capture bar stays a slim bar in the middle instead of filling the space.
7. In Kwezt open **More**, scroll to **Widget look**, pick a background colour and set the corner slider,
   then tap **Apply to widgets**. *You see:* "Widget look saved", and all Kwezt widgets on the home screen
   change. **Reset** goes back to the dark default.

Please tell me if a reminder arrived late or not at all, and send a screenshot of the widgets.

### Android

1. On the phone, open this page and tap `kwezt-android.apk`. *You see:* the download finishing.
2. Tap the downloaded file. If Android asks, allow your browser to "install unknown apps", then tap **Install**.
   Play Protect may warn about an unknown developer: tap **More details → Install anyway**.
3. **Measure cold start:** close Kwezt fully (swipe it away in Recent apps), wait 5 seconds, then open it.
   *You see:* "Journal ready in N ms" in green (within the 1500 ms budget) or red (over). Repeat 3 times;
   the "median" line shows your typical time.
4. **Add the tile:** swipe down twice from the top, tap the pencil (edit) icon, drag **Kwezt quest** into the tiles.
5. Tap the **Kwezt quest** tile. *You see:* a small "Quick capture" box with the keyboard up and
   "ready in N ms" under the text field. Type a task and tap **Add**. *You see:* "Saved to Kwezt inbox".
6. Open Kwezt. *You see:* your task in **Inbox** and the capture time (budget 300 ms) in **Quick capture**.
7. **Add the widget:** long-press an empty spot on the home screen → **Widgets** → **Kwezt** →
   drag **Kwezt quick capture** onto the screen. *You see:* a dark bar saying "New quest…".
   Tap it: the same capture box opens.
8. Bonus: long-press the Kwezt icon on the home screen and pick **Quick capture**.
9. In Kwezt, drag the page up and down with your finger. *You see:* it scrolls.

### Linux Mint

1. Download `kwezt-linux-x86_64.tar.gz` and double-click it, then extract `kwezt.x86_64`.
2. Right-click `kwezt.x86_64` → **Properties → Permissions** → tick **Allow executing file as program**.
3. Double-click it. *You see:* the Kwezt window with the start-up time.

### Windows

1. Download `kwezt-windows-x86_64.zip`, right-click it → **Extract All**.
2. Double-click `Kwezt.exe`. If SmartScreen says "Windows protected your PC", click **More info → Run anyway**
   (the test build is not code-signed).
3. *You see:* the Kwezt window with the start-up time.

Please send the numbers from steps 3 and 6 (Android) back in the Kwezt project.

### Sync two computers over your network

You need the `kwezt` command (see above) on both computers, both on the same home network.

1. On the computer that already has your Kwezt data, run: `kwezt pair`
   *You see:* `On the new device, run:  kwezt join 42-381-907` (your code differs) and a second line with an address.
2. On the other computer, run the `kwezt join ...` line exactly as shown.
   *You see:* `Joined <name>'s profile from <computer>. Synced: ...`. The first computer says `<computer> joined ...`.
   If it says no device found, use the longer `kwezt join <code> <address>` line from step 1 instead.
3. On both computers run: `kwezt balance`
   *You see:* the same Favor, Debt and XP on both.
4. On the first computer run `kwezt lan` and leave that window open.
   *You see:* `Listening on port 47821.` On Windows, allow access when the firewall asks.
5. On the second computer run: `kwezt done "Test sync #easy"`, then `kwezt sync`
   *You see:* `Synced with <first computer>: 0 events in, 1 event out.` and the first computer's window shows it too.
6. `kwezt peers` lists the devices you have synced with; `kwezt profile name "Your name"` sets the name others see when pairing.

### Pair and sync from the apps (0.10.0)

Phone and computer on the same Wi-Fi.

1. On the computer, open the Kwezt app and click **More**.
   *You see:* the card "Your devices" with "this computer: <name>", the **Sync now** and **Show code** buttons, and "Sync on its own: every 15 min".
   If you already paired with `kwezt pair`, your phone is listed there.
2. Click **Show code**.
   *You see:* a big gold code such as `42-381-907`.
3. On the phone, go to **More → Your devices**, type the code and tap **Join**.
   *You see:* `Joined <name>'s profile from <computer>.` on the phone, and `<phone> joined your profile.` on the computer.
4. Add a task on the phone, then wait about 30 seconds with the computer app open.
   *You see:* the task appears in the computer app without clicking anything.
5. Keep the phone app open. On the computer, set **Sync on its own** to **Off** and add a task there.
   *You see:* after 30 seconds the task is still not on the phone. Click **Sync now** on the computer, and it arrives.
   Set it back to every 15 min afterwards.
6. Optional: run `kwezt lan install` with the command tool, then close the app.
   *You see:* the "Kwezt now syncs in the background" message. Phone changes keep reaching the computer (`kwezt list`).

### Sync your phone

Phone and computer on the same Wi-Fi. The computer needs the `kwezt` command (see above).

1. Install `kwezt-android.apk` on the phone (it updates the earlier test app), open Kwezt and tap **More**.
   *You see:* a card "Your devices" at the top, showing your profile and "No other devices yet".
2. On the computer, run: `kwezt pair`
   *You see:* `On the new device, run:  kwezt join 42-381-907` (your code differs).
3. On the phone, type the 8 digits into the field under "Join your other device" and tap **Join**.
   *You see:* within about 15 seconds `Joined <name>'s profile from <computer>.`, and the computer says `<phone> joined ...`.
   If it says no device found, type the address from the computer's second line into the address field and tap Join again (start `kwezt pair` again first; each code works once).
4. On the computer, run `kwezt lan` and leave it open. On the phone, tap **Sync now**.
   *You see:* `Synced. <computer>: ... in, ... out`. The card's Favor matches `kwezt balance` on the computer.
5. Close the app, quick-capture a task with the Kwezt tile or widget, wait a minute, then run `kwezt list` on the computer.
   *You see:* the captured task in the list.
