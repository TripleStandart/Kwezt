class_name OverlayState
extends RefCounted
## Pure logic of the overlay (tested headless): reads the JSON lines `kwezt-games watch --feed`
## prints and keeps what the window shows.

const BANNER_SECONDS := 3.5
const COLORS := {
	"done": Color(0.95, 0.72, 0.29),
	"bonus": Color(0.55, 0.8, 0.98),
	"bane": Color(0.93, 0.38, 0.38),
	"missed": Color(0.75, 0.72, 0.8),
	"info": Color(0.85, 0.85, 0.9),
}

var favor := 0
var debt := 0
var playtime_secs := 0
var game := ""
var connected := false
## Banners waiting to show, oldest first: [{text, kind}].
var queue: Array[Dictionary] = []


## Applies one feed line. Returns true if something visible changed.
func apply_line(line: String) -> bool:
	var json := JSON.new()
	if json.parse(line.strip_edges()) != OK:
		return false
	var v = json.data
	if typeof(v) != TYPE_DICTIONARY:
		return false
	connected = true
	match str(v.get("type", "")):
		"hud":
			favor = int(v.get("favor", 0))
			debt = int(v.get("debt", 0))
			playtime_secs = int(v.get("playtime_secs", 0))
			var g = v.get("game")
			game = "" if g == null else str(g)
			return true
		"banner":
			# RetroArch already showed it inside the game: don't show it twice.
			if v.get("in_retroarch", false):
				return false
			queue.append({"text": str(v.get("text", "")), "kind": str(v.get("kind", "info"))})
			return true
	return false


func hud_text() -> String:
	var parts := ["%d Favor" % favor]
	if debt > 0:
		parts.append("%d Debt" % debt)
	if playtime_secs != 0:
		parts.append(format_secs(playtime_secs) + " play")
	return "  ·  ".join(parts)


static func format_secs(s: int) -> String:
	var neg := "-" if s < 0 else ""
	s = absi(s)
	if s >= 3600:
		return "%s%d h %02d min" % [neg, s / 3600, (s % 3600) / 60]
	return "%s%d min" % [neg, (s + 59) / 60]


static func color_for(kind: String) -> Color:
	return COLORS.get(kind, COLORS["info"])


## Reads the `--show <hex>` argument kwezt-games passes: hex of a JSON object
## {banners: [{text, kind}], favor, debt, playtime_secs}. Returns false if it is not valid.
func apply_show(hex: String) -> bool:
	if hex.is_empty() or hex.length() % 2 != 0 or not hex.is_valid_hex_number():
		return false
	var json := JSON.new()
	if json.parse(hex.hex_decode().get_string_from_utf8()) != OK or typeof(json.data) != TYPE_DICTIONARY:
		return false
	var v: Dictionary = json.data
	favor = int(v.get("favor", 0))
	debt = int(v.get("debt", 0))
	playtime_secs = int(v.get("playtime_secs", 0))
	for b in v.get("banners", []):
		if typeof(b) == TYPE_DICTIONARY:
			queue.append({"text": str(b.get("text", "")), "kind": str(b.get("kind", "info"))})
	return not queue.is_empty()


## Splits a banner text into what the window shows big and small:
## "Quest complete! Water plants  +20 Favor" -> {headline: "QUEST COMPLETE", title: "Water plants",
## amount: 20, unit: "Favor"}. amount is 0 when the text names none.
static func split_banner(text: String) -> Dictionary:
	var out := {"headline": "", "title": text.strip_edges(), "amount": 0, "unit": ""}
	var re := RegEx.create_from_string("^(Quest complete!|Bonus!|Bane!|Missed:)\\s*(.*?)(?:\\s+\\+(\\d+) (Favor|Debt))?$")
	var m := re.search(text.strip_edges())
	if m == null:
		return out
	out["headline"] = m.get_string(1).trim_suffix("!").trim_suffix(":").to_upper()
	out["title"] = m.get_string(2).strip_edges()
	if m.get_string(3) != "":
		out["amount"] = int(m.get_string(3))
		out["unit"] = m.get_string(4)
	return out
