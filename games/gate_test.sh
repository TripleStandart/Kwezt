#!/usr/bin/env bash
# End-to-end test of the launcher gate (no game needed: "sh -c" stands in for a game).
# Usage: games/gate_test.sh <dir with kwezt and kwezt-games>
set -uo pipefail
BIN=$(realpath "$1"); G="$BIN/kwezt-games"; K="$BIN/kwezt"
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
export KWEZT_DATA_DIR=$T/data KWEZT_GATE_UI=text PATH="/usr/bin:/bin"
fail() { echo "FAIL: $*"; exit 1; }
pass() { echo "PASS: $*"; }

out=$("$G" gate -- sh -c 'echo GAME-RAN; exit 7' </dev/null); code=$?
grep -q GAME-RAN <<<"$out" && [ $code = 7 ] || fail "free game runs and keeps its exit code ($code)"
pass "debt_only: game starts, exit code passed through"

"$K" miss "Taxes #epic ~5h !1" >/dev/null; "$K" miss "Taxes 2 #epic ~5h !1" >/dev/null   # 2 x 113 Debt
out=$("$G" gate -- sh -c 'echo GAME-RAN' </dev/null 2>&1); code=$?
! grep -q GAME-RAN <<<"$out" && [ $code = 1 ] && grep -q "Games are locked" <<<"$out" || fail "debt lock blocks: $out"
pass "Debt at the limit blocks the game"

echo '{ "gate": { "override_wait_secs": 2 } }' > "$KWEZT_DATA_DIR/games.json"
out=$(printf 'yes\nshort\nfriends are visiting tonight\n' | "$G" gate --name Test -- sh -c 'echo GAME-RAN' 2>&1)
grep -q GAME-RAN <<<"$out" || fail "override lets the game run: $out"
"$K" log 3 | grep -q "Gate override (Test): friends are visiting tonight" || fail "override logged"
pass "override after the wait with a typed reason, logged as Debt"

"$K" pay 1000 "test reset" >/dev/null
echo '{ "gate": { "mode": "playtime" } }' > "$KWEZT_DATA_DIR/games.json"
out=$("$G" gate -- sh -c 'echo GAME-RAN' </dev/null 2>&1); code=$?
! grep -q GAME-RAN <<<"$out" && grep -q "No playtime left" <<<"$out" || fail "playtime mode needs playtime: $out"
pass "playtime mode blocks without playtime"

"$K" done "Clean kitchen #hard ~45m" >/dev/null
"$G" playtime buy 10 | grep -q "Bought 10 min of playtime for 10 Favor" || fail "buy playtime"
out=$("$G" gate --name Short -- sh -c 'sleep 3; echo GAME-RAN' </dev/null 2>&1)
grep -q GAME-RAN <<<"$out" || fail "game runs with playtime: $out"
"$K" log 1 | grep -q "played    Short" || fail "playtime used is recorded"
"$G" playtime | grep -q "Playtime left: 10 min" || fail "about 3 s used, 10 min shown (rounded up)"
pass "playtime voucher bought, used and recorded"
# Gate every Steam game at once, in a fake Steam folder.
S=$T/steam; mkdir -p "$S/steamapps" "$S/userdata/42/config"
printf '"AppState"\n{\n\t"appid"\t\t"620"\n\t"name"\t\t"Portal 2"\n}\n' > "$S/steamapps/appmanifest_620.acf"
printf '"UserLocalConfigStore"\n{\n\t"Software"\n\t{\n\t\t"Valve"\n\t\t{\n\t\t\t"Steam"\n\t\t\t{\n\t\t\t\t"apps"\n\t\t\t\t{\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n' > "$S/userdata/42/config/localconfig.vdf"
export KWEZT_STEAM_DIR=$S
"$G" gate steam list | grep -q "\[free\]  620      Portal 2" || fail "steam list shows a free game"
"$G" gate steam on | grep -q "Gate added to 1 launch option" || fail "steam on"
grep -q 'kwezt-games\\" gate -- %command%' "$S/userdata/42/config/localconfig.vdf" || fail "launch option written"
"$G" gate steam list | grep -q "\[gated\] 620" || fail "steam list shows it gated"
"$G" gate steam off | grep -q "Gate removed from 1" || fail "steam off"
! grep -q "LaunchOptions" "$S/userdata/42/config/localconfig.vdf" || fail "launch option removed again"
pass "gate steam on/off edits Steam launch options"
echo "All gate checks passed."
