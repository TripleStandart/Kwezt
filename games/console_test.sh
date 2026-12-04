#!/usr/bin/env bash
# Console boons end to end, Linux: a terminal window stands in for the game (what Kwezt types
# lands in a file). Needs xvfb-run, xterm and xdotool.
# Usage: games/console_test.sh <dir with kwezt and kwezt-games>
set -uo pipefail
BIN=$(realpath "$1")
if [ -z "${DISPLAY:-}" ]; then exec xvfb-run -a -s "-screen 0 800x600x24" "$0" "$@"; fi
G="$BIN/kwezt-games"; K="$BIN/kwezt"
T=$(mktemp -d)
export KWEZT_DATA_DIR=$T/data KWEZT_RETROARCH_CFG=$T/none.cfg KWEZT_STEAM_DIR=$T/nosteam XDG_SESSION_TYPE=x11
W=""; X=""
fail() { echo "FAIL: $*"; cat "$T/watch.log" 2>/dev/null | tail -20; kill $W $X 2>/dev/null; rm -rf "$T"; exit 1; }
pass() { echo "PASS: $*"; }
mkdir -p "$T/data/consoles"
printf '#!/bin/bash\nstty -icanon 2>/dev/null\nwhile IFS= read -r -n1 c; do printf "%%s" "${c:- }" >> "%s"; done\n' "$T/typed.txt" > "$T/kwezt-fakegame.sh"; chmod +x "$T/kwezt-fakegame.sh"
cat > "$T/data/consoles/fake.json" <<'JSON'
{ "game": "Fake Game", "process": ["kwezt-fakegame.sh"], "console": { "open": "F1", "close": "" },
  "boons": [ { "id": "gold", "name": "500 gold", "cost": 10, "commands": ["player.additem f 500"] },
             { "id": "heal", "name": "Heal", "cost": 5, "commands": ["restore health", "restore stamina"] } ] }
JSON
cat > "$T/data/consoles/fake-codes.json" <<'JSON'
{ "game": "Fake Codes", "process": ["kwezt-fakegame.sh"], "console": { "open": "", "enter": false },
  "boons": [ { "id": "kfa", "name": "All weapons", "cost": 5, "commands": ["IDKFA"] } ] }
JSON
out=$("$G" console add skyrim); grep -q "Added Skyrim Special Edition (4 boons)" <<<"$out" || fail "console add: $out"
out=$("$G" console list); grep -q "Fake Game (2 boons)" <<<"$out" && grep -q "500 gold" <<<"$out" || fail "console list: $out"
pass "add and list console packs"

out=$("$G" console buy gold 2>&1); grep -q "no running game" <<<"$out" || fail "buy without the game running: $out"
xterm -title fakegame -e "$T/kwezt-fakegame.sh" & X=$!
sleep 2
xdotool windowfocus "$(xdotool search --name fakegame | head -1)"; sleep 0.5
out=$("$G" console buy gold 2>&1); grep -q "not enough Favor" <<<"$out" || fail "buy without Favor: $out"
"$K" done "Water plants #medium" >/dev/null
out=$("$G" console buy gold 2>&1); grep -q "Boon typed: 500 gold" <<<"$out" || fail "console buy: $out"
sleep 0.5; grep -q "player.additem f 500" "$T/typed.txt" || fail "the command reached the game window"
pass "console buy types the command into the game"
out=$("$G" console buy kfa 2>&1); grep -q "Boon typed: All weapons" <<<"$out" || fail "cheat code buy: $out"
sleep 0.5; grep -q "IDKFA" "$T/typed.txt" || fail "the cheat code reached the game window"
pass "a cheat code pack types the code with no console"

"$G" watch > "$T/watch.log" 2>&1 & W=$!
for _ in $(seq 20); do grep -q "Shop updated" "$T/watch.log" && break; sleep 0.5; done
grep -q "Shop updated: 7 game boon" "$T/watch.log" || fail "console boons listed in the shop"
python3 - "$T/data/events.jsonl" <<'PY'
import json, sys, time
e = {"id": "phone-buy-heal", "device": "phone", "at_ms": int(time.time() * 1000), "type": "item_bought",
     "item": "boon:fake-game:heal", "name": "Heal", "kind": "game", "cost": 5, "currency": "favor"}
open(sys.argv[1], "a").write(json.dumps(e) + "\n")
PY
for _ in $(seq 20); do grep -q "redeem:phone-buy-heal" "$T/data/events.jsonl" && break; sleep 0.5; done
grep -q "redeem:phone-buy-heal" "$T/data/events.jsonl" || fail "shop console boon claimed"
sleep 0.5; grep -q "restore stamina" "$T/typed.txt" || fail "shop boon typed into the game"
pass "a console boon bought in the shop is typed when the game is in front"
kill $W $X 2>/dev/null; rm -rf "$T"
echo "All console boon checks passed."
