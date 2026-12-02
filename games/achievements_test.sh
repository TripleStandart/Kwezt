#!/usr/bin/env bash
# End-to-end test of the RetroAchievements bonus against a local fake API server.
# Usage: games/achievements_test.sh <dir with kwezt and kwezt-games>
set -uo pipefail
BIN=$(realpath "$1"); G="$BIN/kwezt-games"; K="$BIN/kwezt"
T=$(mktemp -d); mkdir -p "$T/www/API"
export KWEZT_DATA_DIR=$T/data KWEZT_RA_BASE=http://127.0.0.1:18765
fail() { echo "FAIL: $*"; exit 1; }
echo '[]' > "$T/www/API/API_GetUserRecentAchievements.php"
(cd "$T/www" && exec python3 -m http.server 18765 --bind 127.0.0.1 >/dev/null 2>&1) & SRV=$!
trap 'kill $SRV; rm -rf "$T"' EXIT
sleep 1
"$G" ra connect tester KEY123 | grep -q "Linked RetroAchievements as tester" || fail "connect"
NOW=$(date -u -d '+1 min' '+%Y-%m-%d %H:%M:%S')
cat > "$T/www/API/API_GetUserRecentAchievements.php" <<JSON
[{"Date":"$NOW","HardcoreMode":1,"AchievementID":4242,"Title":"First Steps","Points":10,"GameTitle":"Test Game"},
 {"Date":"$NOW","HardcoreMode":0,"AchievementID":4243,"Title":"Huge","Points":200,"GameTitle":"Test Game"}]
JSON
out=$("$G" ra pull); echo "$out"
grep -q "Achievement: First Steps (Test Game)  +5 Favor" <<<"$out" || fail "first unlock pays half its points"
grep -q "Achievement: Huge (Test Game)  +45 Favor" <<<"$out" || fail "daily cap of 50"
"$G" ra pull | grep -q "No new achievements" || fail "never paid twice"
"$K" balance | grep -q "Favor 50 " || fail "balance"
echo "PASS: RetroAchievements unlocks pay a capped bonus once"
