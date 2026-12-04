#!/usr/bin/env bash
# End-to-end test of the block list guard: while games are locked, a listed program that starts
# is closed; one that was already running is kept; nothing is closed while unlocked.
# "sleep" stands in for a game. Usage: games/guard_test.sh <dir with kwezt and kwezt-games>
set -uo pipefail
BIN=$(realpath "$1"); G="$BIN/kwezt-games"; K="$BIN/kwezt"
T=$(mktemp -d); export KWEZT_DATA_DIR=$T/data
fail() { echo "FAIL: $*"; cat "$T/w.log" 2>/dev/null; exit 1; }
pass() { echo "PASS: $*"; }
"$G" block add sleep | grep -q "Added 1" || fail "block add"
"$G" block list | grep -q "1. sleep" || fail "block list"
sleep 120 & EARLY=$!
"$G" watch > "$T/w.log" 2>&1 & W=$!
trap 'kill $W $EARLY 2>/dev/null; rm -rf "$T"' EXIT
python3 -c "import time; time.sleep(3)"
"$K" miss "Taxes #epic ~5h !1" >/dev/null; "$K" miss "Taxes 2 #epic ~5h !1" >/dev/null   # 226 Debt: locked
python3 -c 'import time; time.sleep(3)'
sleep 120 & LATE=$!
python3 -c 'import time; time.sleep(4)'
! kill -0 $LATE 2>/dev/null || fail "a blocked program started while locked keeps running"
kill -0 $EARLY 2>/dev/null || fail "a program running before the lock was closed"
grep -q "Locked: sleep cannot start" "$T/w.log" || fail "no message about the closed program"
pass "while locked, new starts are closed and running ones kept"
"$K" pay 300 "test reset" >/dev/null
python3 -c 'import time; time.sleep(3)'
sleep 120 & FREE=$!
python3 -c 'import time; time.sleep(4)'
kill -0 $FREE 2>/dev/null || fail "closed while unlocked"
kill $FREE
pass "unlocked: blocked programs run"
echo "All guard checks passed."
