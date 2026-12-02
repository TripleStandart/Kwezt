#!/usr/bin/env bash
# End-to-end test of the RetroAchievements and Steam bonuses (test mode only; off by default) against a local fake API server.
# Usage: games/achievements_test.sh <dir with kwezt and kwezt-games>
set -uo pipefail
BIN=$(realpath "$1"); G="$BIN/kwezt-games"; K="$BIN/kwezt"
T=$(mktemp -d); mkdir -p "$T/www/API"
export KWEZT_DATA_DIR=$T/data KWEZT_RA_BASE=http://127.0.0.1:18765 KWEZT_STEAM_BASE=http://127.0.0.1:18765
fail() { echo "FAIL: $*"; exit 1; }
echo '[]' > "$T/www/API/API_GetUserRecentAchievements.php"
(cd "$T/www" && exec python3 -m http.server 18765 --bind 127.0.0.1 >/dev/null 2>&1) & SRV=$!
trap 'kill $SRV; rm -rf "$T"' EXIT
sleep 1
# Off by default: Favor only comes from tasks and habits.
out=$("$G" ra connect tester KEY123 2>&1 || true); echo "$out"
grep -q "Achievement rewards are off" <<<"$out" || fail "achievements must be off by default"
out=$("$G" steam pull 2>&1 || true)
grep -q "Achievement rewards are off" <<<"$out" || fail "steam off by default"
mkdir -p "$T/data"; echo '{"achievements":{"test_mode":true}}' > "$T/data/games.json"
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

# Steam: the daily cap is already used up today, so a new unlock is recorded with 0 Favor.
mkdir -p "$T/www/IPlayerService/GetRecentlyPlayedGames/v1" "$T/www/ISteamUserStats/GetPlayerAchievements/v1"
echo '{"response":{"total_count":1,"games":[{"appid":620,"name":"Portal 2"}]}}' > "$T/www/IPlayerService/GetRecentlyPlayedGames/v1/index.html"
echo '{"playerstats":{"gameName":"Portal 2","achievements":[]}}' > "$T/www/ISteamUserStats/GetPlayerAchievements/v1/index.html"
"$G" steam connect 76561197960287930 KEY | grep -q "Linked Steam (1 game" || fail "steam connect"
UT=$(( $(date +%s) + 30 ))
echo "{\"playerstats\":{\"gameName\":\"Portal 2\",\"achievements\":[{\"apiname\":\"A1\",\"achieved\":1,\"unlocktime\":$UT,\"name\":\"Wake Up Call\"}],\"success\":true}}" > "$T/www/ISteamUserStats/GetPlayerAchievements/v1/index.html"
out=$("$G" steam pull); echo "$out"
grep -q "Achievement: Wake Up Call (Portal 2)  +0 Favor" <<<"$out" || fail "steam unlock recorded, capped at 0 today"
"$G" steam pull | grep -q "No new achievements" || fail "steam never paid twice"
echo "PASS: Steam unlocks are recorded once and share the daily cap"
