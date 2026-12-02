class_name OverlayState
extends RefCounted
## Pure logic of the overlay (tested headless): reads the JSON lines `kwezt-games watch --feed`
## prints and keeps what the window shows.

const BANNER_SECONDS := 4.0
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
