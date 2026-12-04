extends RefCounted
## Kwezt's look. The colours, corner rounding, border width and text size live in
## res://ui/kwezt_palette.tres: open it in the Godot editor and change them in the Inspector.
## The theme itself is built by the reusable addon in res://addons/theme_palette/.
##
## A look the user picked in the app (More > App look) is saved to user://themes/active.json and
## replaces the default palette at start-up.

const DEFAULT_PALETTE := preload("res://ui/kwezt_palette.tres")
const THEMES_DIR := "user://themes"
const ACTIVE_FILE := "user://themes/active.json"

static var palette: ThemePalette = _load_active()

# Short names used all over the app's scripts (read once, at start-up).
static var BG: Color = palette.background
static var CARD: Color = palette.surface
static var RAISED: Color = palette.raised
static var RAISED_HOVER: Color = palette.raised_hover
static var FIELD: Color = palette.field
static var LINE: Color = palette.line
static var GOLD: Color = palette.accent
static var TEXT: Color = palette.text
static var MUTED: Color = palette.muted
static var GOOD: Color = palette.good
static var BAD: Color = palette.bad

## Colours for the kinds of words in a quick-add line (and their chips).
static var TOKEN_COLORS: Dictionary = _token_colors()


static func _load_active() -> ThemePalette:
	var p := ThemePalette.load_json(ACTIVE_FILE, DEFAULT_PALETTE)
	return p if p != null else DEFAULT_PALETTE.duplicate(true)


static func _token_colors() -> Dictionary:
	var out := {}
	for k in ["day", "time", "repeat", "remind", "grade", "priority", "estimate", "tag", "project"]:
		out[k] = palette.color(k, DEFAULT_PALETTE.color(k, palette.muted))
	return out


static func box(bg: Color, radius := 12, border := Color(0, 0, 0, 0), border_w := 0, pad_h := 14.0, pad_v := 10.0) -> StyleBoxFlat:
	return ThemePaletteBuilder.box(bg, radius, border, border_w, pad_h, pad_v)


static func build() -> Theme:
	return ThemePaletteBuilder.build(palette)


## Hands the look to native screens (Android quick capture reads widgets/app_look.json), using
## the reusable WidgetBridge addon. Unchanged looks are not written again.
static func publish_look() -> void:
	var d := {"corner_radius": palette.corner_radius, "font_size": palette.font_size}
	for k in ["background", "surface", "field", "line", "accent", "text", "muted"]:
		d[k] = (palette.get(k) as Color).to_argb32()
	WidgetBridge.new("").publish("app_look", d)


## Makes `p` the look used from the next start (the app also rebuilds its screens at once).
static func set_active(p: ThemePalette) -> void:
	p.save_json(ACTIVE_FILE)
	palette = p
	BG = p.background
	CARD = p.surface
	RAISED = p.raised
	RAISED_HOVER = p.raised_hover
	FIELD = p.field
	LINE = p.line
	GOLD = p.accent
	TEXT = p.text
	MUTED = p.muted
	GOOD = p.good
	BAD = p.bad
	TOKEN_COLORS = _token_colors()


## Back to the palette shipped with the app.
static func reset_active() -> void:
	DirAccess.remove_absolute(ACTIVE_FILE)
	set_active(DEFAULT_PALETTE.duplicate(true))
	DirAccess.remove_absolute(ACTIVE_FILE)
