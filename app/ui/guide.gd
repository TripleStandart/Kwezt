extends RefCounted
## The Guide: every rule and every marker on one page, with examples. Shown from the "?"
## button and from More. Text in BBCode for a RichTextLabel.

const SECTIONS := [
	["Adding a task", """Type a task in the box at the top and press [b]Add[/b] (or Enter). Plain words are the name. Words that start with a marker add details. Under the box you see each marker in colour with what Kwezt understood, so you know right away. Tap a suggestion to finish a word.

Prefer buttons? Tap [b]⋯[/b] next to Add (or ✎ on any task). The editor has buttons for every option and shows the typed form at the bottom, so you learn the markers as you go."""],
	["Day: @", """[color=#5aa9ff]@today[/color]  [color=#5aa9ff]@tomorrow[/color] (or @tom)
[color=#5aa9ff]@mon[/color] … [color=#5aa9ff]@sun[/color]  the next such day (today counts)
[color=#5aa9ff]@24.12[/color]  24 December (day first). Also [color=#5aa9ff]@24.12.2027[/color], [color=#5aa9ff]@24/12[/color] or [color=#5aa9ff]@2026-12-24[/color]
[color=#5aa9ff]@+3d[/color]  in 3 days, [color=#5aa9ff]@+2w[/color] in 2 weeks, [color=#5aa9ff]@+1m[/color] in a month
Kwezt days start at 4 AM, so 1 AM still counts as yesterday."""],
	["Time: @ with a clock", """[color=#5aa9ff]@14:00[/color]  [color=#5aa9ff]@9:30[/color]  24-hour clock. A time without a day means today.
In the editor, tap [b]Set a time[/b]: type the hour and minutes, or drag the boxes up and down.
Example: [b]Dentist @fri @14:00[/b]"""],
	["Repeat: *", """[color=#b48cff]*daily[/color]  [color=#b48cff]*weekdays[/color] (Mon to Fri)  [color=#b48cff]*weekly[/color]  [color=#b48cff]*monthly[/color]  [color=#b48cff]*yearly[/color]
[color=#b48cff]*2d[/color] every 2 days, [color=#b48cff]*3w[/color] every 3 weeks
[color=#b48cff]*mon,thu[/color]  on those weekdays
[color=#b48cff]*after-weekly[/color]  a week after you last finished it
Example: [b]Bins out @mon *weekly[/b]"""],
	["Reminder: ^", """[color=#ffb35a]^0[/color] at the time, [color=#ffb35a]^15m[/color] 15 minutes before, [color=#ffb35a]^1h[/color] an hour before, [color=#ffb35a]^1d[/color] a day before.
Without a time the reminder counts from 9:00. On the phone it is a notification, also when Kwezt is closed. On a computer it shows while Kwezt is open, and also when it is closed once you tick that under [b]More > Reminders[/b]. That card also sends a test."""],
	["Difficulty: #", """[color=#7bd88f]#trivial[/color]  [color=#7bd88f]#easy[/color]  [color=#7bd88f]#medium[/color]  [color=#7bd88f]#hard[/color]  [color=#7bd88f]#epic[/color]
Harder pays more Favor, and a missed graded task adds Debt. No difficulty = easy, and it never costs Debt. Any other #word is a tag."""],
	["Importance and length: ! and ~", """[color=#ff7a7a]!1[/color] urgent, [color=#ff7a7a]!2[/color] important, !3 normal, !4 low. Urgent and important tasks go to the top and pay a bit more.
[color=#4fd1c5]~30m[/color]  [color=#4fd1c5]~2h[/color]  how long it takes; longer tasks pay more.
[color=#e58fd6]+Home[/color]  a project."""],
	["Tags, projects and views", """[color=#9a94ad]#garden[/color]  any # word that is not a difficulty is a tag. A task can have many.
[color=#e58fd6]+Home[/color]  one project per task. The editor (✎) has both under "Tags and project".
On [b]Tasks[/b], tap a tag chip to see only those tasks. Tap [b]＋ View[/b] to save your own view: pick tags, projects, difficulty, importance, dates or habits, then how to sort and group. Views sync to your other devices."""],
	["Habits", """A habit is a task that repeats and counts your streak. Open [b]Habits[/b] and tap [b]New habit[/b], or tick "Track as a habit" in the editor. Give it a time and a reminder (for example 07:30, at the time) and your phone reminds you every day.
The streak grows by one each time you finish it on its day, and a missed day starts it again.
[color=#f2b84b]Streak bonus:[/color] from day 8 of a streak, each day pays 2 % more Favor, up to +50 % at day 32.
[color=#f2b84b]Several times a day:[/color] pick "Times per day" in the editor (for example 3× for water). The button counts up (1/3, 2/3, 3/3), each time pays Favor, and the day counts for the streak once all are done. A day with 1 of 3 done charges Debt for the 2 missing (graded habits only).
[color=#f2b84b]Progress:[/color] the top of the Habits tab shows the last 12 weeks of habit check-ins as squares (brighter = more of your habits done), and each habit shows a strip of its last 4 weeks (gold = done, dim = partly, dark = missed, faint = not due)."""],
	["Focus flows", """The Focus tab runs rounds of focus with short breaks. After the last round of a flow comes a long break. Set the lengths, the number of rounds and whether breaks start by themselves under [b]Timer settings[/b] (or pick a preset like Classic 25/5).
When a flow is complete you get a banner and, if you picked a task, a button to tick that task off. Focus time itself pays no Favor: Favor only comes from finishing tasks and habits."""],
	["Favor and Debt", """Finishing a task earns [color=#f2b84b]Favor[/color]: 10 × difficulty × length × importance. A graded task still open when its day ends adds Debt the next day. Finishing it late pays half and gives the Debt back.
Spend Favor on rewards and game time; too much Debt locks games until you catch up."""],
	["Breaking bad habits", """On [b]Habits[/b], tap [b]Break one[/b]. Pick [b]Quit[/b] (aim for zero from today) or [b]Cut down[/b] (14 days of just logging, then a limit 10 % under your usual that gets 10 % lower each week you keep it 80 % of the time; under 50 % it eases back).
[color=#7bd88f]Clean days pay[/color]: each day (or week) at or under the limit pays Favor and drops a chest. The further you are from where you started, the more it pays; quitting completely pays double, and a streak adds up to +50 %.
[color=#7bd88f]Resisted an urge?[/color] Tap it: it pays right away (up to 5 times a day).
Milestones: 1, 3, 7, 14, 30, 60, 90, 180 and 365 clean days in a row each drop a chest, once per habit.
[b]Slips[/b]: log them honestly. A slip only ends that day's reward: half your streak stays and your best run is kept. Debt only if you switch it on for that habit, and then only when you are worse than your usual."""],
	["Rewards: chests, buffs and cards", """Every finished task pays Favor and drops a [b]chest[/b]: common, rare, epic or legendary. Bigger tasks drop better chests. Open them in the [b]Shop[/b] tab: Favor, [color=#b48cff]Shards[/color] and sometimes a Boon card.
[b]Buffs[/b] raise a finish (shown as chips on the task): [color=#f2b84b]Bounty[/color] +50 % (one task a day), [color=#7bd88f]Combo[/color] +10 % per task finished within 2 hours of the last (up to +50 %), [color=#7bd88f]Early[/color] +10 % before its day or time, [color=#7bd88f]Focused[/color] +20 % after a focus round on it.
[b]Boon cards[/b]: Momentum (+50 % for 3 tasks), Double up (next task x2), Pardon (forgives your last miss, up to 100 Debt), Coupon (a reward up to 100 Favor for free).
Luck only ever adds: nothing random can take anything away."""],
	["Levels, badges and progress", """Every Favor point you ever earn is [b]XP[/b]. Each level drops a chest (levels 5, 10, 15... better ones) and unlocks cosmetics.
[b]Badges[/b] (bronze, silver, gold) for quests, habits, streaks, focus, chests, early finishes, bounties, combos and more. They are never taken.
The [b]Progress[/b] tab shows your week's grade, streaks, a heatmap of the last 6 months, Favor per week and a grid per habit."""],
	["The shop and the Collector", """Add your own rewards in the Shop (real-life treats, game time, in-game gifts) with a price in Favor. Buy, enjoy it for real, then tap [b]Enjoyed[/b]. Game time adds to your playtime for gated games. Cosmetics (celebration effects, sounds, titles, badge frames) cost Shards.
With 100 Debt or more, Favor prices rise by 25 %.
[color=#ff7a7a]The Collector[/color]: when a graded task is missed, it takes your newest reward you have not enjoyed yet and holds it for 72 hours. Finish the task late or pay a ransom (half its price) to get it back; otherwise it is destroyed. Cosmetics, badges and game time are never taken."""],
	["Screens and widgets", """[b]Today[/b]: overdue first, then today (your phone calendar too, when switched on), then important.
[b]Calendar[/b]: week or month. [b]Tasks[/b]: everything open. [b]Focus[/b]: a 25/5 timer. [b]Shop[/b]: chests, cards and rewards. [b]Progress[/b]: level, charts, badges.
[b]More[/b]: reminders, which tabs to show, phone calendar (show its events, or put your tasks into it), widget look, your devices, start-up times.
Home-screen widgets (long-press the home screen, Widgets, Kwezt): quick capture, today, up next, week, month, inbox and habits (tap a habit there to tick it off)."""],
]


static func bbcode() -> String:
	var out := ""
	for s in SECTIONS:
		out += "[font_size=22][color=#f2b84b]%s[/color][/font_size]\n%s\n\n" % [s[0], s[1]]
	return out
