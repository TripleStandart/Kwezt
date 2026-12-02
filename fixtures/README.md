# Shared rule fixtures

Test cases that every Kwezt rule engine must pass: the Rust core, the Taskbound C# engine
(Vintage Story mod) and anything else that grades tasks. The numbers live in JSON so all
engines are tested against exactly the same expectations.

## Files

| File | What it holds |
| --- | --- |
| `grading/tables.json` | The grading numbers: D (difficulty), T (time), S (stakes/priority), Favor and Debt per W |
| `grading/cases.json` | 50 cases: an input item plus the expected grade, factors, Favor and Debt |
| `check.py` | Runs the cases. Contains a small reference grader in Python |
| `habits/` | Recurring tasks, frequency habits, growing rewards, bad habits. Run `python3 fixtures/check_habits.py`; see `habits/README.md` |

## Run the check

You need Python 3.8 or newer (Linux Mint has it already; on Windows install it from python.org).

1. Open a terminal in the `kwezt` folder.
2. Run `python3 fixtures/check.py` (on Windows: `py fixtures\check.py`).
3. You should see `All 50 cases passed.`

Add `-v` to list every case. GitHub Actions runs the same check on every push.

To check another engine, give it a command that reads `{"tables": ..., "input": ...}` on stdin
and prints the result as JSON: `python3 fixtures/check.py --impl "cargo run -q --bin grade"`.

## The rules these cases pin down

1. **Grade source, strongest first:** local in-app override > grade tag from the source app >
   bracket word at the end of the name (`Meditate (medium)`) > untagged.
2. **Grade words:** `trivial`, `easy`, `medium`, `hard`, `epic`. Case is ignored, a leading `#` on
   a tag is ignored, other tags are ignored. If several grade tags are present, the first wins.
3. **Bracket words** only count at the very end of the name (trailing spaces allowed) and only if
   the word is a grade word. They work for habits and tasks.
4. **Untagged** items count as `easy`, earn Favor and are **never punished** (Debt 0 on a miss).
   An override turns an untagged item into a graded one, so it can then cost Debt.
5. **The override replaces only D.** Estimate (T) and priority (S) still come from the source.
   The override is local and is never written back to the source app (not testable here; the
   adapters' own tests cover it).
6. **W = D × T × S.** Finishing earns `round_half_up(10 × W)` Favor, missing costs
   `round_half_up(6 × W)` Debt. A finished task never costs Debt and a missed one never pays Favor.

## Provisional numbers

The project rules fix the formula (W = D × T × S, 10 × W Favor, 6 × W Debt) but not the
values of D, T and S. `tables.json` uses these defaults until they are compared with the
Taskbound C# engine:

- **D:** trivial 0.5, easy 1, medium 2, hard 3, epic 5
- **T:** no estimate or up to 15 min 1.0; up to 60 min 1.25; up to 2 h 1.5; up to 4 h 2.0; longer 2.5
- **S:** priority 1 = 1.5, priority 2 = 1.25, priority 3, 4 or none = 1.0

If the C# engine uses other values, change `tables.json` and the expected numbers in
`cases.json` together, then re-run the check.

## Adding a case

Copy an existing case in `cases.json`, give it a new unique `id`, change the input, work out the
expected numbers by hand (not by running an engine), and run the check.
