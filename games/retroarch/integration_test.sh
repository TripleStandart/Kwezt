#!/usr/bin/env bash
# End-to-end test against a real RetroArch, on Linux or on Windows (Git Bash). Needs: RetroArch,
# the mGBA libretro core, Python 3, and the built kwezt + kwezt-games binaries.
# Usage: games/retroarch/integration_test.sh <dir with kwezt and kwezt-games> <mgba core .so/.dll>
# RA_BIN = the RetroArch program (default: retroarch).
set -euo pipefail
BIN=$(realpath "$1"); CORE=$2; RA_BIN=${RA_BIN:-retroarch}
HERE=$(cd "$(dirname "$0")" && pwd)
EXE=""; PY=python3; WIN=""
case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) EXE=.exe; PY=python; WIN=1;; esac
w() { if [ -n "$WIN" ]; then cygpath -w "$1"; else printf '%s' "$1"; fi; }
T=$(mktemp -d)
export HOME=$T/home XDG_CONFIG_HOME=$T/home/.config
mkdir -p "$XDG_CONFIG_HOME/retroarch" "$T/data/boons"
CFG=$XDG_CONFIG_HOME/retroarch/retroarch.cfg
export KWEZT_DATA_DIR=$(w "$T/data") KWEZT_RETROARCH_CFG=$(w "$CFG")
cat > "$CFG" <<CFG
video_driver = "null"
audio_driver = "null"
input_driver = "null"
menu_driver = "null"
pause_nonactive = "false"
config_save_on_exit = "false"
CFG
cp "$HERE/kwezt-test.json" "$T/data/boons/"
echo '{ "pause_on_miss_secs": 3 }' > "$T/data/games.json"
$PY "$HERE/make_test_rom.py" "$T/kwezt-test.gb"
G="$BIN/kwezt-games$EXE"; K="$BIN/kwezt$EXE"
pass() { echo "PASS: $*"; }
fail() { echo "FAIL: $*"; tail -20 "$T/ra.log" || true; exit 1; }
status() { $PY - <<'PY'
import socket
s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM); s.settimeout(1)
s.sendto(b"GET_STATUS",("127.0.0.1",55355)); print(s.recv(512).decode().split()[1])
PY
}

"$G" setup | tee "$T/out"; grep -q "Turned on network commands" "$T/out" || fail "setup"
pass "setup turned on network commands"

"$RA_BIN" --config "$(w "$CFG")" -L "$(w "$CORE")" "$(w "$T/kwezt-test.gb")" --verbose > "$T/ra.log" 2>&1 &
RA=$!
cleanup() {
  kill $RA $W 2>/dev/null || true
  if [ -n "$WIN" ]; then taskkill //F //IM retroarch.exe >/dev/null 2>&1 || true; sleep 1; fi
  rm -rf "$T" 2>/dev/null || true
}
trap cleanup EXIT
W=""
# Up to 60 s: RetroArch on a CI runner can be slow to start (it passed in 20 s most times).
for _ in $(seq 120); do "$G" status > "$T/out" 2>&1 && break; sleep 0.5; done
cat "$T/out"
grep -q "Game: kwezt-test" "$T/out" || fail "status shows the game"
grep -q "Memory boons work" "$T/out" || fail "memory boons available"
pass "status"

"$G" say "Hello from the Kwezt test" | grep -q "Banner sent" || fail "say"; pass "banner"

"$G" peek C100 1 | grep -q "C100  03" || fail "lives start at 3"
out=$("$G" buy lives 2>&1 || true); grep -q "not enough Favor" <<<"$out" || fail "buy without Favor is refused: $out"
"$G" peek C100 1 | grep -q "C100  03" || fail "refused buy changed nothing"
"$K" done "Water plants #medium" >/dev/null
"$G" buy lives | tee "$T/out"; grep -q "Boon applied" "$T/out" || fail "buy"
"$G" peek C100 1 | grep -q "C100  09" || fail "lives are 9 after the boon"
"$K" balance | grep -q "Favor 10 " || fail "boon cost 10 Favor"
pass "boon bought, applied and paid"

# A slow CI runner can take over a second to start kwezt-games, so look for PAUSED for up to 3 s.
"$G" pause 4 & P=$!
seen=""; for _ in $(seq 12); do sleep 0.25; [ "$(status 2>/dev/null)" = PAUSED ] && { seen=1; break; }; done
[ -n "$seen" ] || fail "pause bane pauses"
wait $P; sleep 0.5; [ "$(status)" = PLAYING ] || fail "pause bane resumes"
pass "pause bane"

"$G" watch > "$T/watch.log" 2>&1 & W=$!
sleep 4
"$K" done "Dishes" >/dev/null
sleep 2; grep -q "Quest complete! Dishes" "$T/watch.log" || { cat "$T/watch.log"; fail "watch banner"; }
pass "watch shows a banner for a finished quest"
"$K" miss "Gym #hard" >/dev/null
sleep 2.5; [ "$(status)" = PAUSED ] || { cat "$T/watch.log"; fail "missed quest pauses"; }
sleep 4; [ "$(status)" = PLAYING ] || { cat "$T/watch.log"; fail "game resumes after the bane"; }
pass "watch pauses for a missed graded quest, then resumes"
kill $W

# Guided memory search: find the lives counter (9 after the boon) as it changes, save a boon.
poke() { $PY -c "import socket;s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM);s.sendto(b'WRITE_CORE_MEMORY $1 $2',('127.0.0.1',55355))"; sleep 0.5; }
# Output goes to a variable first: "| grep -q" stops reading early and pipefail would fail.
out=$("$G" find start lives); grep -q "Game Boy" <<<"$out" || fail "find start: $out"
"$G" find 9 >/dev/null || fail "find 9"
poke C100 04
"$G" find 4 | tee "$T/out"; grep -q "1 place(s) left" "$T/out" && grep -q "00C100" "$T/out" || fail "find narrows to C100"
poke C100 06
out=$("$G" find up); grep -q "00C100" <<<"$out" || fail "find up keeps C100"
"$G" find save 7 5 | tee "$T/out"; grep -q "Saved boon" "$T/out" || fail "find save"
out=$("$G" buy lives2); grep -q "Boon applied" <<<"$out" || fail "buy the found boon"
"$G" peek C100 1 | grep -q "C100  07" || fail "found boon sets lives to 7"
pass "memory search finds lives and makes a boon"

# Shop boons: the helper lists boons in the shop; one bought on another device (here written
# straight into the ledger, as a phone sync would) is applied in the running game and claimed.
"$G" watch > "$T/watch2.log" 2>&1 & W=$!
for _ in $(seq 20); do grep -q "Shop updated" "$T/watch2.log" && break; sleep 0.5; done
grep -q "Shop updated: 3 game boon" "$T/watch2.log" || { cat "$T/watch2.log"; fail "helper lists boons in the shop"; }
grep -q 'game_boons' "$T/data/events.jsonl" || fail "game_boons setting in the ledger"
$PY - "$T/data/events.jsonl" <<'PY'
import json, sys, time
e = {"id": "phone-buy-1", "device": "phone", "at_ms": int(time.time() * 1000), "type": "item_bought",
     "item": "boon:kwezt-test-game-boy:lives", "name": "Full lives", "kind": "game", "cost": 10, "currency": "favor"}
open(sys.argv[1], "a").write(json.dumps(e) + "\n")
PY
for _ in $(seq 20); do grep -q "redeem:phone-buy-1" "$T/data/events.jsonl" && break; sleep 0.5; done
grep -q "redeem:phone-buy-1" "$T/data/events.jsonl" || { cat "$T/watch2.log"; fail "shop boon claimed"; }
"$G" peek C100 1 | grep -q "C100  09" || fail "shop boon sets lives to 9"
grep -q "Applied boon from the shop" "$T/watch2.log" || fail "helper says it applied the boon"
kill $W; W=""
pass "boon bought in the shop is applied in the game"

printf 'cheevos_enable = "true"\ncheevos_hardcore_mode_enable = "true"\n' >> "$CFG"
out=$("$G" buy lives 2>&1 || true); grep -q "never touches online play" <<<"$out" || fail "hardcore blocks boons: $out"
pass "RetroAchievements hardcore mode blocks boons"
echo "All RetroArch integration checks passed."
trap - EXIT
cleanup
exit 0
