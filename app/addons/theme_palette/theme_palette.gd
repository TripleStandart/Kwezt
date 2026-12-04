@tool
class_name ThemePalette
extends Resource
## A whole app look in one Resource: colours, corner rounding, border width and text size.
##
## Edit a .tres of this type in the Inspector and every screen built with ThemePaletteBuilder
## follows. Palettes also save to and load from small JSON files, so users can keep their own
## looks (see save_json / load_json / list_saved) and sync them like any other data.

signal palette_changed

@export var display_name := "Untitled"

@export_group("Colours")
## Window background behind everything.
@export var background := Color("16141f"):
	set(v): background = v; _changed()
## Cards and panels.
@export var surface := Color("221f2e"):
	set(v): surface = v; _changed()
## Buttons and raised controls.
@export var raised := Color("2c2840"):
	set(v): raised = v; _changed()
## Buttons under the mouse.
@export var raised_hover := Color("37324f"):
	set(v): raised_hover = v; _changed()
## Text boxes.
@export var field := Color("1b1926"):
	set(v): field = v; _changed()
## Thin lines, outlines and scroll bars.
@export var line := Color("3a3550"):
	set(v): line = v; _changed()
## Highlights, titles, pressed buttons.
@export var accent := Color("f2b84b"):
	set(v): accent = v; _changed()
## Main text.
@export var text := Color("ece8f5"):
	set(v): text = v; _changed()
## Hints, dates, secondary text.
@export var muted := Color("9a94ad"):
	set(v): muted = v; _changed()
## Success, rewards.
@export var good := Color("7bd88f"):
	set(v): good = v; _changed()
## Warnings, overdue, losses.
@export var bad := Color("ff7a7a"):
	set(v): bad = v; _changed()
## Your own extra named colours (for example token colours). Keys are names, values Colors.
@export var extra := {}:
	set(v): extra = v; _changed()

@export_group("Shape")
@export_range(0, 40) var corner_radius := 12:
	set(v): corner_radius = v; _changed()
@export_range(0, 8) var border_width := 1:
	set(v): border_width = v; _changed()
@export_range(10, 30) var font_size := 20:
	set(v): font_size = v; _changed()

@export_group("Depth and type")
## Soft shadow under cards and buttons, in pixels (0 = flat).
@export_range(0, 24) var shadow_size := 8:
	set(v): shadow_size = v; _changed()
## The app's font (leave empty for Godot's default). Variable fonts get a bold weight for titles.
@export var font: Font:
	set(v): font = v; _changed()
## Weight for normal text when `font` is a variable font (variable fonts often default to thin).
@export_range(100, 900, 50) var body_weight := 550:
	set(v): body_weight = v; _changed()
## Weight for titles and big numbers when `font` is a variable font (400 normal, 800 extra bold).
@export_range(100, 900, 50) var heading_weight := 800:
	set(v): heading_weight = v; _changed()

## Biggest text size the app offers; layouts are tested at this size (tests/test_big_text.gd).
const MAX_FONT_SIZE := 30
const COLOR_KEYS := ["background", "surface", "raised", "raised_hover", "field", "line",
	"accent", "text", "muted", "good", "bad"]
const NUMBER_KEYS := ["corner_radius", "border_width", "font_size", "shadow_size", "body_weight", "heading_weight"]


func _changed() -> void:
	emit_changed()
	palette_changed.emit()


## A named extra colour, or `fallback` when the palette has none.
func color(name: String, fallback := Color.MAGENTA) -> Color:
	if name in COLOR_KEYS:
		return get(name)
	var v = extra.get(name)
	return v if v is Color else fallback


## Plain data (colours as "#rrggbbaa" strings), ready for JSON.
func to_dict() -> Dictionary:
	var d := {"name": display_name}
	for k in COLOR_KEYS:
		d[k] = "#" + (get(k) as Color).to_html(true)
	for k in NUMBER_KEYS:
		d[k] = get(k)
	var ex := {}
	for k in extra:
		if extra[k] is Color:
			ex[k] = "#" + (extra[k] as Color).to_html(true)
	if not ex.is_empty():
		d["extra"] = ex
	return d


## Copies known keys from `d`; anything missing or malformed keeps its current value.
func apply_dict(d: Dictionary) -> ThemePalette:
	if d.get("name") is String:
		display_name = d["name"]
	for k in COLOR_KEYS:
		if d.get(k) is String and Color.html_is_valid(d[k]):
			set(k, Color.html(d[k]))
	for k in NUMBER_KEYS:
		if d.get(k) is float or d.get(k) is int:
			set(k, int(d[k]))
	if d.get("extra") is Dictionary:
		var ex := extra.duplicate()
		for k in d["extra"]:
			var v = d["extra"][k]
			if v is String and Color.html_is_valid(v):
				ex[k] = Color.html(v)
		extra = ex
	return self


static func from_dict(d: Dictionary, base: ThemePalette = null) -> ThemePalette:
	var p: ThemePalette = base.duplicate(true) if base else ThemePalette.new()
	return p.apply_dict(d)


func save_json(path: String) -> Error:
	DirAccess.make_dir_recursive_absolute(path.get_base_dir())
	var tmp := path + ".tmp"
	var f := FileAccess.open(tmp, FileAccess.WRITE)
	if f == null:
		return FileAccess.get_open_error()
	f.store_string(JSON.stringify(to_dict(), "\t"))
	f.close()
	return DirAccess.rename_absolute(tmp, path)


## Loads a palette saved with save_json, on top of `base` (so new keys get base values).
static func load_json(path: String, base: ThemePalette = null) -> ThemePalette:
	if not FileAccess.file_exists(path):
		return null
	var d = JSON.parse_string(FileAccess.get_file_as_string(path))
	if not d is Dictionary:
		return null
	return from_dict(d, base)


## Names (file names without .json) of the palettes saved in `dir`, sorted.
static func list_saved(dir: String) -> PackedStringArray:
	var out := PackedStringArray()
	if not DirAccess.dir_exists_absolute(dir):
		return out
	for f in DirAccess.get_files_at(dir):
		if f.ends_with(".json"):
			out.append(f.get_basename())
	out.sort()
	return out


## A file-name-safe version of a palette name.
static func file_name(name: String) -> String:
	var s := name.strip_edges().to_lower().validate_filename().replace(" ", "-")
	return s if not s.is_empty() else "palette"
