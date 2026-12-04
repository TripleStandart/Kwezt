#!/usr/bin/env bash
# Log watcher test: a fake Minecraft log; the helper reacts to new lines.
# Usage: games/logwatch_test.sh <dir with kwezt and kwezt-games>
set -uo pipefail
BIN=$(realpath "$1"); G="$BIN/kwezt-games"; K="$BIN/kwezt"
T=$(mktemp -d)
export HOME=$T/home KWEZT_DATA_DIR=$T/data KWEZT_RETROARCH_CFG=$T/none.cfg
fail() { echo "FAIL: $*"; cat "$T/watch.log" 2>/dev/null | tail -20; kill $W 2>/dev/null; rm -rf "$T"; exit 1; }
pass() { echo "PASS: $*"; }
W=""
LOG=$HOME/.minecraft/logs/latest.log
mkdir -p "$(dirname "$LOG")"
echo "[10:00:00] [Render thread/INFO]: [System] [CHAT] Alex has made the advancement [Old News]" > "$LOG"

# Output goes to a variable first: "| grep -q" stops reading early and pipefail would fail.
out=$("$G" logs add minecraft); grep -q "Found its log" <<<"$out" || fail "logs add minecraft finds the log: $out"
out=$("$G" logs list); grep -q "Minecraft: 5 rule" <<<"$out" || fail "logs list: $out"
out=$("$G" logs test minecraft); grep -q "banner: Advancement: Old News!" <<<"$out" || fail "logs test shows the reaction: $out"
pass "add, list and test a watcher"

"$K" add "Water plants today" >/dev/null
"$G" watch > "$T/watch.log" 2>&1 & W=$!
sleep 3
echo "[10:01:00] [Render thread/INFO]: [System] [CHAT] Alex has made the advancement [Stone Age]" >> "$LOG"
for _ in $(seq 20); do grep -q "Stone Age" "$T/watch.log" && break; sleep 0.5; done
grep -q "Advancement: Stone Age!  Next quest: Water plants" "$T/watch.log" || fail "new advancement line gives a banner with the next quest"
! grep -q "Old News" "$T/watch.log" || fail "old lines are not replayed"
pass "new log lines give banners"

"$K" miss "Taxes #epic ~5h !1" >/dev/null; "$K" miss "Taxes 2 #epic ~5h !1" >/dev/null
sleep 2
echo "[10:02:00] [Server thread/INFO]: Saving and pausing game..." >> "$LOG"
for _ in $(seq 20); do grep -q "Good moment to stop" "$T/watch.log" && break; sleep 0.5; done
grep -q "Good moment to stop: games are locked" "$T/watch.log" || fail "pausing while locked says stop"
pass "stop point while games are locked"

for i in 1 2 3 4 5; do echo "[10:03:0$i] [Render thread/INFO]: [System] [CHAT] Alex was slain by Zombie" >> "$LOG"; done
for _ in $(seq 20); do grep -q "5 defeats" "$T/watch.log" && break; sleep 0.5; done
grep -q "5 defeats" "$T/watch.log" || fail "count rule fires at 5"
pass "count rule"
kill $W; rm -rf "$T"
echo "All log watcher checks passed."
