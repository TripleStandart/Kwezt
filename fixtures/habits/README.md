# Recurring tasks and habits: rule fixtures

Test cases for recurring tasks, frequency habits, growing rewards and breaking bad habits.
They follow the "Recurring tasks and habits" section of the design doc. The numbers in
`tables.json` are **proposed defaults** until that section is approved.

## Run the check

1. Open a terminal in the `kwezt` folder.
2. Run `python3 fixtures/check_habits.py` (on Windows: `py fixtures\check_habits.py`).
3. You should see `All 81 habit cases passed.`

Add `-v` to list every case. GitHub Actions runs it on every push, next to `fixtures/check.py`.

To check another engine: `python3 fixtures/check_habits.py --impl "cargo run -q --bin habits"`.
The engine gets `{"suite": ..., "tables": ..., "input": ...}` on stdin and prints the expected keys.

## Files

| File | Cases | What it pins down |
| --- | --- | --- |
| `tables.json` | | Proposed defaults (day boundary, late factor, extra reps, streak growth, reduction steps) |
| `day.json` | 4 | Which day a tick belongs to. A day starts at 04:00, so 01:30 still counts as yesterday |
| `occurrences.json` | 11 | When a recurring task opens, is due and closes: fixed schedule and "after done" |
| `occurrence.json` | 12 | Favor and Debt for one occurrence: on time, late, missed, overdue, recharge |
| `frequency.json` | 15 | One period of an "N times per M units" habit, incl. extra reps, minimum gap, prorated start |
| `growth.json` | 19 | Session length factor, streak multiplier, streak break with shields |
| `reduction.json` | 20 | Bad habits: baseline, one period, the weekly review that moves the target |

## The rules in one page

**Days.** Every rule works on Kwezt days, which start at `day_starts_at` (04:00).

**Recurring tasks.** Each occurrence is graded like a normal task (W = D × T × S).

- *Fixed* schedule: every n days/weeks/months/years from a start date, optionally on chosen
  weekdays. Monthly dates that do not exist (31 Feb) use the month's last day.
- *After done*: the next one opens n units after the day the previous one was finished.
- *Relative deadline*: `due_after_days` (0 = same day). Without one, the occurrence is due the day
  before the next one opens. A fixed occurrence closes when the next one opens, so they never pile up.
- On time: 10 × W. Late (after due, before close): 5 × W, and the miss Debt is cleared.
  Not done by close: 6 × W Debt stays. Untagged items never cost Debt.
- An overdue *after-done* task is charged again every `recharge_every_days` (optional) and a late
  finish clears all of it.

**Frequency habits** ("2 a day", "once every 2 months", "5 in 2 weeks"): `times` per `n` `unit`,
in calendar periods counted from an anchor date (weeks start Monday).

- Each rep up to the target pays 10 × W × streak multiplier. Extra reps pay 25 % of 10 × W, up to as
  many extra reps as the target, then nothing.
- At the end of the period each missing rep costs 6 × W (graded habits only).
- A habit that starts mid-period needs `ceil(times × days left / days in period)` reps that period.
- Optional `min_gap_hours`: a rep sooner than that after the last counted rep only counts as extra.
- A frozen period (sick day, pause) requires nothing.

**Growing rewards.**

- *Session length* (min required, max optional): shorter than the minimum is not a rep. Otherwise
  G = √(minutes ÷ min), with minutes capped at the max, or at 4 × min when there is no max.
  Favor = 10 × W × G × streak multiplier. Missing a rep costs the normal 6 × W (no G).
- *Streak*: multiplier = 1 + 2 % per streak day after day 7, up to day 32 (×1.5). Both days can
  be set per habit; without a maximum it stops at ×2. Only rewards grow, never Debt.
- *Break*: a shield absorbs it. Without a shield the streak keeps half its days (soft reset; hard
  reset is an option). The best streak is always kept.

**Bad habits.** Count times or minutes per day or week.

1. *Baseline*: 14 days of logging only, nothing is rewarded or punished. B0 = mean per period.
2. *Target* L starts 10 % below B0 (never below your goal; goal 0 = quit).
3. *Each period*: at or under L pays 10 × W × (1 + progress), progress = (B0 − L) ÷ B0, so the
   reward grows as you get further from where you started. Between L and your current normal: nothing.
   Worse than your current normal: 6 × W Debt, but only if you switch punishment on (off by default,
   so honest logging never hurts).
4. *Weekly review*: current normal Bc = mean of the last 28 days, never above B0. 80 % or more of
   periods kept: L drops 10 %. Under 50 % kept: L eases back one step. L never sits above Bc or
   below the goal.

## Adding a case

Copy a case in the right file, give it a new unique `id`, work out the expected numbers by hand,
and run the check.
