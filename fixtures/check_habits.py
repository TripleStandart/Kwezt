#!/usr/bin/env python3
"""Kwezt shared rule fixtures for recurring tasks and habits: checker and reference engine.

Run from the repo root:

    python3 fixtures/check_habits.py                 # check the built-in reference engine
    python3 fixtures/check_habits.py --impl "CMD"    # check another engine (Rust core, C# mod, ...)

With --impl, CMD is started once per case. It receives one JSON object on stdin,
{"suite": <suite name>, "tables": <habits/tables.json>, "input": <case input>}, and must
print one JSON object with the same keys as the case's "expect" block.

Suites (one file each in fixtures/habits/):
    day          which Kwezt day a timestamp belongs to (day boundary)
    occurrences  when a recurring task opens, is due and closes
    occurrence   Favor and Debt for one occurrence (on time, late, missed)
    frequency    one period of a frequency habit (N times per M units)
    growth       session-length factor, streak multiplier, streak break
    reduction    breaking a bad habit: baseline, one period, one review

Needs only Python 3.8+ (no extra packages). Exit code 0 means every case passed.
"""

import argparse
import calendar
import json
import math
import shlex
import subprocess
import sys
from datetime import date, datetime, timedelta
from decimal import ROUND_HALF_UP, Decimal
from pathlib import Path

HERE = Path(__file__).resolve().parent
HABITS = HERE / "habits"
SUITES = ["day", "occurrences", "occurrence", "frequency", "growth", "reduction"]
WEEKDAYS = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]
FLOAT_TOLERANCE = 1e-4


# ---------------------------------------------------------------- helpers

def d(s):
    return date.fromisoformat(s) if s else None


def iso(x):
    return x.isoformat() if x else None


def dec(x):
    return Decimal(str(x))


def round_half_up(x):
    return int(dec(x).quantize(Decimal("1"), rounding=ROUND_HALF_UP))


def round2(x):
    return float(dec(x).quantize(Decimal("0.01"), rounding=ROUND_HALF_UP))


def kwezt_day(timestamp, day_starts_at):
    """A timestamp before the day boundary still belongs to the previous day."""
    ts = datetime.fromisoformat(timestamp)
    h, m = (int(p) for p in day_starts_at.split(":"))
    return (ts - timedelta(hours=h, minutes=m)).date()


def add_months(anchor, months):
    """Add months to the anchor date, clamping to the month's last day (Jan 31 + 1 month = Feb 28)."""
    total = anchor.month - 1 + months
    year, month = anchor.year + total // 12, total % 12 + 1
    return date(year, month, min(anchor.day, calendar.monthrange(year, month)[1]))


def add_units(anchor, n, unit):
    if unit == "day":
        return anchor + timedelta(days=n)
    if unit == "week":
        return anchor + timedelta(weeks=n)
    if unit == "month":
        return add_months(anchor, n)
    if unit == "year":
        return add_months(anchor, 12 * n)
    raise ValueError(f"unknown unit {unit!r}")


# ---------------------------------------------------------------- suite: day

def suite_day(inp, tables):
    boundary = inp.get("day_starts_at") or tables["day_starts_at"]
    return {"day": iso(kwezt_day(inp["timestamp"], boundary))}


# ---------------------------------------------------------------- suite: occurrences

def fixed_opens(rec, until):
    """Yield the opening days of a fixed-schedule recurrence, in order, up to `until` (inclusive)."""
    start = d(rec["start"])
    n, unit = rec["every"]["n"], rec["every"]["unit"]
    on = rec.get("on")
    if on:
        if unit != "week":
            raise ValueError("'on' weekdays need unit 'week'")
        week0 = start - timedelta(days=start.weekday())
        k = 0
        while True:
            week = week0 + timedelta(weeks=k * n)
            if week > until:
                return
            for wd in sorted(WEEKDAYS.index(x) for x in on):
                day = week + timedelta(days=wd)
                if start <= day <= until:
                    yield day
            k += 1
    else:
        k = 0
        while True:
            day = add_units(start, k * n, unit)
            if day > until:
                return
            yield day
            k += 1


def suite_occurrences(inp, tables):
    rec = inp["recurrence"]
    frm, to = d(inp["from"]), d(inp["to"])
    ends = rec.get("ends") or {}
    after = rec.get("due_after_days")
    out = []
    if rec["mode"] == "fixed":
        # list the series well past `to`, so the last occurrence in range still knows its close day
        # The close day is always the next opening of the unlimited series, so the last occurrence
        # before 'until' or 'count' ends the series gets the same deadline as the others.
        full = list(fixed_opens(rec, to + timedelta(days=800)))
        series = full
        if ends.get("until"):
            series = [o for o in series if o <= d(ends["until"])]
        if ends.get("count"):
            series = series[: ends["count"]]
        for i, op in enumerate(series):
            if not frm <= op <= to:
                continue
            close = full[i + 1]
            last_due = close - timedelta(days=1) if close else None
            if after is None:
                due = last_due
            else:
                due = op + timedelta(days=after)
                if last_due and due > last_due:
                    due = last_due
            out.append({"open": iso(op), "due": iso(due), "close": iso(close)})
    elif rec["mode"] == "after_done":
        n, unit = rec["every"]["n"], rec["every"]["unit"]
        done = [d(x) for x in inp.get("done", [])]
        op = d(rec["start"])
        i = 0
        while op <= to:
            due = op + timedelta(days=after) if after is not None else None
            fin = done[i] if i < len(done) else None
            if op >= frm:
                out.append({"open": iso(op), "due": iso(due), "close": None, "done": iso(fin)})
            if fin is None:
                break
            op = add_units(fin, n, unit)
            i += 1
            if ends.get("count") and i >= ends["count"]:
                break
    else:
        raise ValueError(f"unknown mode {rec['mode']!r}")
    return {"occurrences": out}


# ---------------------------------------------------------------- suite: occurrence

def suite_occurrence(inp, tables):
    W = dec(inp["W"])
    punishable = inp["punishable"]
    due, close = d(inp["due"]), d(inp.get("close"))
    done, today = d(inp.get("done")), d(inp["evaluate_on"])
    recharge = inp.get("recharge_every_days")
    miss_debt = round_half_up(dec(tables["debt_per_w"]) * W) if punishable else 0

    if done and close and done >= close:
        done = None  # the occurrence had already closed; a tick after that does not count
    if done and done > today:
        done = None

    def charges_until(last_day):
        """How many times the miss was charged up to last_day (inclusive)."""
        if due is None or last_day <= due:
            return 0
        if not recharge:
            return 1
        return 1 + (last_day - due - timedelta(days=1)).days // recharge

    if done and (due is None or done <= due):
        return {"state": "on_time", "favor": round_half_up(dec(tables["favor_per_w"]) * W), "debt": 0, "debt_cleared": 0}
    if done:
        charged = charges_until(done) * miss_debt
        favor = round_half_up(dec(tables["favor_per_w"]) * dec(tables["late_favor_factor"]) * W)
        return {"state": "late", "favor": favor, "debt": charged, "debt_cleared": charged}
    if close and today >= close:
        return {"state": "missed", "favor": 0, "debt": charges_until(close - timedelta(days=1)) * miss_debt, "debt_cleared": 0}
    charged = charges_until(today) * miss_debt
    return {"state": "overdue" if due and today > due else "open", "favor": 0, "debt": charged, "debt_cleared": 0}


# ---------------------------------------------------------------- suite: frequency

def period_of(target, day):
    """The calendar period (first day, last day) of a frequency target that contains `day`."""
    anchor = d(target["anchor"])
    n, unit = target["per"]["n"], target["per"]["unit"]
    k = 0
    if day >= anchor:
        # walk forward; periods are short enough for fixtures and engines can do this arithmetically
        while add_units(anchor, (k + 1) * n, unit) <= day:
            k += 1
    else:
        while add_units(anchor, k * n, unit) > day:
            k -= 1
    first = add_units(anchor, k * n, unit)
    return first, add_units(anchor, (k + 1) * n, unit) - timedelta(days=1)


def suite_frequency(inp, tables):
    target = inp["target"]
    boundary = inp.get("day_starts_at") or tables["day_starts_at"]
    W = dec(inp["W"])
    mult = dec(inp.get("streak_mult", 1))
    first, last = period_of(target, d(inp["period_containing"]))
    start = d(inp.get("habit_start")) or first
    days_in = (last - first).days + 1
    if inp.get("frozen"):
        required = 0
    elif start > first:
        remaining = (last - start).days + 1
        required = math.ceil(target["times"] * remaining / days_in)
    else:
        required = target["times"]

    gap = timedelta(hours=target.get("min_gap_hours") or 0)
    extra_cap = required if required else target["times"]
    rep_favor_full = round_half_up(dec(tables["favor_per_w"]) * W * mult)
    rep_favor_extra = round_half_up(dec(tables["favor_per_w"]) * W * dec(tables["extra_rep_favor_factor"]))
    counted, extra, favors, last_counted = 0, 0, [], None
    for ts in sorted(inp["reps"]):
        if not first <= kwezt_day(ts, boundary) <= last:
            continue
        t = datetime.fromisoformat(ts)
        spaced = last_counted is None or t - last_counted >= gap
        if counted < required and spaced:
            counted += 1
            last_counted = t
            favors.append(rep_favor_full)
        elif extra < extra_cap:
            extra += 1
            favors.append(rep_favor_extra)
        else:
            favors.append(0)
    missing = max(0, required - counted)
    debt = round_half_up(dec(tables["debt_per_w"]) * W * missing) if inp["punishable"] else 0
    return {
        "period_first": iso(first),
        "period_last": iso(last),
        "required": required,
        "counted": counted,
        "rep_favor": favors,
        "met": counted >= required,
        "debt": debt,
    }


# ---------------------------------------------------------------- suite: growth

def streak_mult(streak_days, g, tables):
    rate = dec(g.get("rate", tables["streak_growth"]["rate_per_day"]))
    after = g.get("grow_after_days", tables["streak_growth"]["grow_after_days"])
    until = g.get("grow_until_days", tables["streak_growth"]["grow_until_days"])
    cap = rate * (until - after) if until is not None else dec(tables["streak_growth"]["hard_cap_bonus"])
    bonus = min(rate * max(0, streak_days - after), cap)
    return 1 + bonus


def suite_growth(inp, tables):
    op = inp["op"]
    if op == "session":
        mn, mx, mins = inp["min_minutes"], inp.get("max_minutes"), inp["minutes"]
        if mins < mn:
            return {"counts": False, "G": 0.0, "favor": 0}
        cap = mx if mx is not None else tables["session"]["no_max_cap_times_min"] * mn
        G = math.sqrt(min(mins, cap) / mn)
        favor = round_half_up(float(dec(tables["favor_per_w"]) * dec(inp["W"]) * dec(inp.get("streak_mult", 1))) * G)
        return {"counts": True, "G": G, "favor": favor}
    if op == "streak_mult":
        return {"mult": float(streak_mult(inp["streak_days"], inp, tables))}
    if op == "break":
        if inp["shields"] > 0:
            return {"streak_days": inp["streak_days"], "shields": inp["shields"] - 1, "best": max(inp["best"], inp["streak_days"])}
        reset = inp.get("reset", tables["streak_growth"]["reset"])
        after = inp["streak_days"] // 2 if reset == "soft" else 0
        return {"streak_days": after, "shields": 0, "best": max(inp["best"], inp["streak_days"])}
    raise ValueError(f"unknown growth op {op!r}")


# ---------------------------------------------------------------- suite: reduction

def suite_reduction(inp, tables):
    r = tables["reduction"]
    step = dec(inp.get("step", r["step"]))
    goal = dec(inp.get("goal", 0))
    op = inp["op"]
    if op == "baseline":
        counts = inp["counts"]
        per = inp.get("days_per_period", 1)
        periods = dec(len(counts)) / dec(per)
        B0 = round2(dec(sum(counts)) / periods)
        L = round2(max(goal, dec(B0) * (1 - step)))
        return {"B0": B0, "Bc": B0, "L": L}
    if op == "period":
        W = dec(inp["W"])
        B0, Bc, L, c = dec(inp["B0"]), dec(inp["Bc"]), dec(inp["L"]), dec(inp["count"])
        if c <= L:
            progress = 1 + (B0 - L) / B0 if B0 > 0 else Decimal(1)
            favor = round_half_up(dec(tables["favor_per_w"]) * W * progress * dec(inp.get("streak_mult", 1)))
            return {"kept": True, "favor": favor, "debt": 0}
        worse = c > Bc
        debt = round_half_up(dec(tables["debt_per_w"]) * W) if (worse and inp["punish"] and inp["punishable"]) else 0
        return {"kept": False, "favor": 0, "debt": debt}
    if op == "review":
        B0, L = dec(inp["B0"]), dec(inp["L"])
        recent = inp["recent_counts"]
        per = inp.get("days_per_period", 1)
        Bc = round2(min(B0, dec(sum(recent)) / (dec(len(recent)) / dec(per))))
        ratio = dec(inp["kept"]) / dec(inp["periods"])
        if ratio >= dec(r["tighten_at"]):
            action, L = "tighten", max(goal, dec(round2(L * (1 - step))))
        elif ratio < dec(r["relax_below"]):
            action, L = "relax", min(dec(Bc), dec(round2(L / (1 - step))))
        else:
            action = "hold"
        L = max(goal, min(L, dec(Bc)))  # the target never sits above your recent normal, nor below the goal
        return {"action": action, "Bc": Bc, "L": float(L)}
    raise ValueError(f"unknown reduction op {op!r}")


ENGINE = {
    "day": suite_day,
    "occurrences": suite_occurrences,
    "occurrence": suite_occurrence,
    "frequency": suite_frequency,
    "growth": suite_growth,
    "reduction": suite_reduction,
}


# ---------------------------------------------------------------- runner

def run_external(cmd, suite, tables, item):
    payload = json.dumps({"suite": suite, "tables": tables, "input": item})
    proc = subprocess.run(shlex.split(cmd), input=payload, capture_output=True, text=True, timeout=30)
    if proc.returncode != 0:
        raise RuntimeError(f"exit {proc.returncode}: {proc.stderr.strip()}")
    return json.loads(proc.stdout)


def same(a, b):
    if isinstance(a, bool) or isinstance(b, bool):
        return a is b
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return abs(a - b) < FLOAT_TOLERANCE
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(same(x, y) for x, y in zip(a, b))
    if isinstance(a, dict) and isinstance(b, dict):
        return a.keys() == b.keys() and all(same(a[k], b[k]) for k in a)
    return a == b


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--impl", help="command of an external engine to check instead of the reference engine")
    parser.add_argument("-v", "--verbose", action="store_true", help="print every case, not only failures")
    args = parser.parse_args()

    tables = json.loads((HABITS / "tables.json").read_text(encoding="utf-8"))
    engine = f"external engine `{args.impl}`" if args.impl else "reference engine (fixtures/check_habits.py)"
    total = failed = 0
    seen = set()
    for suite in SUITES:
        cases = json.loads((HABITS / f"{suite}.json").read_text(encoding="utf-8"))["cases"]
        print(f"{suite}: {len(cases)} cases")
        for case in cases:
            total += 1
            problems = []
            cid = case.get("id")
            if cid in seen:
                problems.append("duplicate id")
            seen.add(cid)
            try:
                got = run_external(args.impl, suite, tables, case["input"]) if args.impl else ENGINE[suite](case["input"], tables)
                for key, want in case["expect"].items():
                    if not same(got.get(key), want):
                        problems.append(f"{key}: expected {want!r}, got {got.get(key)!r}")
            except Exception as exc:  # noqa: BLE001 - report any engine failure as a case failure
                problems.append(f"error: {exc!r}")
            if problems:
                failed += 1
                print(f"  FAIL {cid}")
                for p in problems:
                    print(f"       {p}")
            elif args.verbose:
                print(f"  ok   {cid}")

    print(f"Checked {engine}.")
    if failed:
        print(f"{failed} of {total} habit cases FAILED")
        return 1
    print(f"All {total} habit cases passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
