#!/usr/bin/env python3
"""Kwezt shared rule fixtures: checker and reference grader.

Run from the repo root:

    python3 fixtures/check.py                 # check the built-in reference grader
    python3 fixtures/check.py --impl "CMD"    # check another engine (Rust core, C# mod, ...)

With --impl, CMD is started once per case. It receives one JSON object on stdin,
{"tables": <tables.json>, "input": <case input>}, and must print one JSON object
with the same keys as a case's "expect" block.

Needs only Python 3.8+ (no extra packages). Exit code 0 means every case passed.
"""

import argparse
import json
import re
import shlex
import subprocess
import sys
from decimal import ROUND_HALF_UP, Decimal
from pathlib import Path

HERE = Path(__file__).resolve().parent
GRADING = HERE / "grading"

EXPECT_KEYS = ["grade", "grade_source", "punishable", "D", "T", "S", "W", "favor", "debt"]
INPUT_KEYS = ["kind", "title", "tags", "estimate_minutes", "priority", "override", "event"]

BRACKET_RE = re.compile(r"\(([A-Za-z]+)\)\s*$")


# ---------------------------------------------------------------- reference grader

def resolve_grade(item, tables):
    """Return (grade, source). Order: override > tag > bracket word > untagged."""
    grades = tables["grades"]
    override = item.get("override")
    if override:
        if override not in grades:
            raise ValueError(f"unknown override grade {override!r}")
        return override, "override"
    for tag in item.get("tags") or []:
        word = tag.lstrip("#").strip().lower()
        if word in grades:
            return word, "tag"
    match = BRACKET_RE.search(item.get("title") or "")
    if match and match.group(1).lower() in grades:
        return match.group(1).lower(), "bracket"
    return tables["untagged_grade"], "untagged"


def time_factor(minutes, tables):
    t = tables["time"]
    if not minutes:
        return Decimal(str(t["none"]))
    for row in t["brackets"]:
        if row["max_minutes"] is None or minutes <= row["max_minutes"]:
            return Decimal(str(row["factor"]))
    raise ValueError("time brackets must end with max_minutes: null")


def stakes_factor(priority, tables):
    s = tables["stakes"]
    if priority is None:
        return Decimal(str(s["none"]))
    return Decimal(str(s["by_priority"][str(priority)]))


def round_half_up(x):
    return int(x.quantize(Decimal("1"), rounding=ROUND_HALF_UP))


def grade(item, tables):
    g, source = resolve_grade(item, tables)
    punishable = source != "untagged"
    D = Decimal(str(tables["difficulty"][g]))
    T = time_factor(item.get("estimate_minutes"), tables)
    S = stakes_factor(item.get("priority"), tables)
    W = D * T * S
    done = item["event"] == "done"
    favor = round_half_up(tables["favor_per_w"] * W) if done else 0
    debt = round_half_up(tables["debt_per_w"] * W) if (not done and punishable) else 0
    return {
        "grade": g,
        "grade_source": source,
        "punishable": punishable,
        "D": float(D),
        "T": float(T),
        "S": float(S),
        "W": float(W),
        "favor": favor,
        "debt": debt,
    }


# ---------------------------------------------------------------- runner

def run_external(cmd, tables, item):
    payload = json.dumps({"tables": tables, "input": item})
    proc = subprocess.run(shlex.split(cmd), input=payload, capture_output=True, text=True, timeout=30)
    if proc.returncode != 0:
        raise RuntimeError(f"exit {proc.returncode}: {proc.stderr.strip()}")
    return json.loads(proc.stdout)


def same(a, b):
    if isinstance(a, bool) or isinstance(b, bool):
        return a is b
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return abs(a - b) < 1e-9
    return a == b


def validate_case(case):
    problems = []
    for key in ("id", "input", "expect"):
        if key not in case:
            problems.append(f"missing '{key}'")
    if problems:
        return problems
    for key in INPUT_KEYS:
        if key not in case["input"]:
            problems.append(f"input missing '{key}'")
    for key in EXPECT_KEYS:
        if key not in case["expect"]:
            problems.append(f"expect missing '{key}'")
    if case["input"].get("event") not in ("done", "missed"):
        problems.append("input.event must be 'done' or 'missed'")
    if case["input"].get("kind") not in ("task", "habit"):
        problems.append("input.kind must be 'task' or 'habit'")
    return problems


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--impl", help="command of an external engine to check instead of the reference grader")
    parser.add_argument("-v", "--verbose", action="store_true", help="print every case, not only failures")
    args = parser.parse_args()

    tables = json.loads((GRADING / "tables.json").read_text(encoding="utf-8"))
    suite = json.loads((GRADING / "cases.json").read_text(encoding="utf-8"))
    cases = suite["cases"]

    ids = [c.get("id") for c in cases]
    dupes = sorted({i for i in ids if ids.count(i) > 1})
    if dupes:
        print(f"Duplicate case ids: {', '.join(dupes)}")
        return 2

    engine = f"external engine `{args.impl}`" if args.impl else "reference grader (fixtures/check.py)"
    print(f"Kwezt grading fixtures: {len(cases)} cases, checking {engine}")

    failed = 0
    for case in cases:
        problems = validate_case(case)
        if not problems:
            try:
                got = run_external(args.impl, tables, case["input"]) if args.impl else grade(case["input"], tables)
                for key in EXPECT_KEYS:
                    if not same(got.get(key), case["expect"][key]):
                        problems.append(f"{key}: expected {case['expect'][key]!r}, got {got.get(key)!r}")
            except Exception as exc:  # noqa: BLE001 - report any engine failure as a case failure
                problems.append(f"error: {exc}")
        if problems:
            failed += 1
            print(f"  FAIL {case.get('id')}")
            for p in problems:
                print(f"       {p}")
        elif args.verbose:
            print(f"  ok   {case['id']}")

    if failed:
        print(f"{failed} of {len(cases)} cases FAILED")
        return 1
    print(f"All {len(cases)} cases passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
