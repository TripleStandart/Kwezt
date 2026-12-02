#!/usr/bin/env bash
# End-to-end test against a real RetroArch (Linux). Needs: retroarch, the mGBA libretro core,
# python3, and the built kwezt + kwezt-games binaries.
# Usage: games/retroarch/integration_test.sh <dir with kwezt and kwezt-games> <mgba core .so>
set -euo pipefail
BIN=$(realpath "$1"); CORE=$2
HERE=$(cd "$(dirname "$0")" && pwd)
T=$(mktemp -d)
export HOME=$T/home XDG_CONFIG_HOME=$T/home/.config KWEZT_DATA_DIR=$T/data
mkdir -p "$XDG_CONFIG_HOME/retroarch" "$KWEZT_DATA_DIR/boons"
CFG=$XDG_CONFIG_HOME/retroarch/retroarch.cfg
cat > "$CFG" <<CFG
video_driver = "null"
audio_driver = "null"
input_driver = "null"
menu_driver = "null"
pause_nonactive = "false"
config_save_on_exit = "false"
CFG
cp "$HERE/kwezt-test.json" "$KWEZT_DATA_DIR/boons/"
echo '{ "pause_on_miss_secs": 3 }' > "$KWEZT_DATA_DIR/games.json"
python3 "$HERE/make_test_rom.py" "$T/kwezt-test.gb"
G="$BIN/kwezt-games"; K="$BIN/kwezt"
pass() { echo "PASS: $*"; }
fail() { echo "FAIL: $*"; tail -20 "$T/ra.log" || true; exit 1; }
status() { python3 - <<'PY'
import socket
s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM); s.settimeout(1)
s.sendto(b"GET_STATUS",("127.0.0.1",55355)); print(s.recv(512).decode().split()[1])
PY
}

"$G" setup | tee "$T/out"; grep -q "Turned on network commands" "$T/out" || fail "setup"
pass "setup turned on network commands"

retroarch --config "$CFG" -L "$CORE" "$T/kwezt-test.gb" --verbose > "$T/ra.log" 2>&1 &
RA=$!
trap 'kill $RA $W 2>/dev/null || true; rm -rf "$T"' EXIT
W=""
for _ in $(seq 20); do "$G" status > "$T/out" 2>&1 && break; sleep 0.5; done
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

"$G" pause 2 & P=$!
sleep 1; [ "$(status)" = PAUSED ] || fail "pause bane pauses"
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

printf 'cheevos_enable = "true"\ncheevos_hardcore_mode_enable = "true"\n' >> "$CFG"
out=$("$G" buy lives 2>&1 || true); grep -q "never touches online play" <<<"$out" || fail "hardcore blocks boons: $out"
pass "RetroAchievements hardcore mode blocks boons"
echo "All RetroArch integration checks passed."
