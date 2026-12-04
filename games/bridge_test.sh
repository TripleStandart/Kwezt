#!/usr/bin/env bash
# Mod bridges end to end: Kwezt hands bought boons to a game mod through a file, the mod (run
# against a small fake of the game's API with lua5.1) gives them and claims them, and Kwezt
# marks them claimed. Usage: games/bridge_test.sh <dir with kwezt and kwezt-games>
set -uo pipefail
BIN=$(realpath "$1"); G="$BIN/kwezt-games"; MODS=$(cd "$(dirname "$0")/mods" && pwd)
T=$(mktemp -d)
export KWEZT_DATA_DIR=$T/data KWEZT_RETROARCH_CFG=$T/none.cfg KWEZT_STEAM_DIR=$T/nosteam
W=""
fail() { echo "FAIL: $*"; tail -20 "$T/watch.log" 2>/dev/null; kill $W 2>/dev/null; rm -rf "$T"; exit 1; }
pass() { echo "PASS: $*"; }
mkdir -p "$T/world" "$T/balatro"
out=$("$G" bridge add luanti "$T/world" 2>&1); grep -q "Added Luanti (5 boons)" <<<"$out" || fail "bridge add luanti: $out"
out=$("$G" bridge add balatro "$T/balatro" 2>&1); grep -q "Added Balatro (5 boons)" <<<"$out" || fail "bridge add balatro: $out"
out=$("$G" bridge list); grep -q "5 diamonds" <<<"$out" || fail "bridge list: $out"
pass "add and list bridges"

"$G" watch > "$T/watch.log" 2>&1 & W=$!
for _ in $(seq 20); do grep -q "Shop updated" "$T/watch.log" && break; sleep 0.5; done
grep -q "Shop updated: 10 game boon" "$T/watch.log" || fail "bridge boons listed in the shop"
python3 - "$T/data/events.jsonl" <<'PY'
import json, sys, time
now = int(time.time() * 1000)
with open(sys.argv[1], "a") as f:
    for i, (item, name) in enumerate([("boon:luanti:diamonds", "5 diamonds"), ("boon:luanti:heal", "Full health"), ("boon:balatro:money", "$10"), ("boon:balatro:joker", "Joker")]):
        f.write(json.dumps({"id": f"buy{i}", "device": "phone", "at_ms": now + i, "type": "item_bought", "item": item,
                            "name": name, "kind": "game", "cost": 5, "currency": "favor"}) + "\n")
PY
for _ in $(seq 20); do grep -q buy1 "$T/world/kwezt_boons.json" 2>/dev/null && grep -q buy3 "$T/balatro/kwezt_boons.json" 2>/dev/null && break; sleep 0.5; done
grep -q '"boon": "diamonds"' "$T/world/kwezt_boons.json" || fail "boons file for the Luanti mod: $(cat "$T/world/kwezt_boons.json")"
pass "bought boons are handed to the mods"

out=$(lua5.1 "$MODS/luanti/test_stub.lua" "$T/world" 2>&1)
grep -q "given 2 again 0 hp 20" <<<"$out" && grep -q "item default:diamond 5" <<<"$out" && grep -q "chat Kwezt boon: 5 diamonds" <<<"$out" || fail "Luanti mod: $out"
out=$(lua5.1 "$MODS/balatro/test_stub.lua" "$T/balatro" 2>&1)
grep -q "given 2 again 0 dollars 10 hands 0 jokers 1" <<<"$out" || fail "Balatro mod: $out"
pass "the mods give each boon once"

for _ in $(seq 20); do [ "$(grep -c '"type":"item_redeemed"' "$T/data/events.jsonl")" -ge 4 ] && break; sleep 0.5; done
for i in 0 1 2 3; do grep -q "redeem:buy$i" "$T/data/events.jsonl" || fail "boon buy$i claimed"; done
sleep 4
grep -q buy0 "$T/world/kwezt_boons.json" && fail "claimed boons leave the boons file"
pass "claimed boons are marked in the shop and leave the file"
kill $W 2>/dev/null; rm -rf "$T"
echo "All bridge checks passed."
