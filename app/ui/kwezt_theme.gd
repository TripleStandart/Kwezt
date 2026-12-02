extends RefCounted
## Kwezt's own look: rounded dark cards, gold accents, big touch targets. Replaces Godot's
## default grey editor style everywhere (buttons, text boxes, tick boxes, sliders, menus).

const BG := Color("16141f")
const CARD := Color("221f2e")
const RAISED := Color("2c2840")
const RAISED_HOVER := Color("37324f")
const FIELD := Color("1b1926")
const LINE := Color("3a3550")
const GOLD := Color("f2b84b")
const TEXT := Color("ece8f5")
const MUTED := Color("9a94ad")
const GOOD := Color("7bd88f")
const BAD := Color("ff7a7a")

## Colours for the kinds of words in a quick-add line (and their chips).
const TOKEN_COLORS := {
	"day": Color("5aa9ff"), "time": Color("5aa9ff"), "repeat": Color("b48cff"),
	"remind": Color("ffb35a"), "grade": Color("7bd88f"), "priority": Color("ff7a7a"),
	"estimate": Color("4fd1c5"), "tag": Color("9a94ad"), "project": Color("e58fd6"),
}


static func box(bg: Color, radius := 12, border := Color(0, 0, 0, 0), border_w := 0, pad_h := 14.0, pad_v := 10.0) -> StyleBoxFlat:
	var sb := StyleBoxFlat.new()
	sb.bg_color = bg
	sb.set_corner_radius_all(radius)
	sb.content_margin_left = pad_h
	sb.content_margin_right = pad_h
	sb.content_margin_top = pad_v
	sb.content_margin_bottom = pad_v
	if border_w > 0:
		sb.border_color = border
		sb.set_border_width_all(border_w)
	sb.anti_aliasing = true
	return sb


static func build() -> Theme:
	var t := Theme.new()
	t.default_font_size = 20

	# Buttons (also tabs and chips: a pressed toggle turns gold).
	t.set_stylebox("normal", "Button", box(RAISED))
	t.set_stylebox("hover", "Button", box(RAISED_HOVER))
	t.set_stylebox("pressed", "Button", box(GOLD))
	t.set_stylebox("hover_pressed", "Button", box(GOLD.lightened(0.1)))
	t.set_stylebox("disabled", "Button", box(CARD))
	t.set_stylebox("focus", "Button", box(Color(0, 0, 0, 0), 12, GOLD.darkened(0.2), 2))
	t.set_color("font_color", "Button", TEXT)
	t.set_color("font_hover_color", "Button", TEXT)
	t.set_color("font_pressed_color", "Button", BG)
	t.set_color("font_hover_pressed_color", "Button", BG)
	t.set_color("font_focus_color", "Button", TEXT)
	t.set_color("font_disabled_color", "Button", MUTED)

	# Text boxes.
	t.set_stylebox("normal", "LineEdit", box(FIELD, 12, LINE, 1, 14, 10))
	t.set_stylebox("focus", "LineEdit", box(Color(0, 0, 0, 0), 12, GOLD, 2, 14, 10))
	t.set_stylebox("read_only", "LineEdit", box(CARD, 12, LINE, 1, 14, 10))
	t.set_color("font_color", "LineEdit", TEXT)
	t.set_color("font_placeholder_color", "LineEdit", MUTED.darkened(0.15))
	t.set_color("caret_color", "LineEdit", GOLD)
	t.set_color("selection_color", "LineEdit", Color(GOLD, 0.35))

	# Tick boxes: our own boxes instead of Godot's icons.
	var plain := box(Color(0, 0, 0, 0), 10, Color(0, 0, 0, 0), 0, 6, 6)
	for s in ["normal", "hover", "pressed", "hover_pressed", "focus", "disabled"]:
		t.set_stylebox(s, "CheckBox", plain)
	t.set_icon("unchecked", "CheckBox", _tick_icon(false))
	t.set_icon("checked", "CheckBox", _tick_icon(true))
	t.set_icon("unchecked_disabled", "CheckBox", _tick_icon(false))
	t.set_icon("checked_disabled", "CheckBox", _tick_icon(true))
	t.set_color("font_color", "CheckBox", TEXT)
	t.set_color("font_hover_color", "CheckBox", TEXT)
	t.set_color("font_pressed_color", "CheckBox", TEXT)
	t.set_color("font_hover_pressed_color", "CheckBox", TEXT)
	t.set_color("font_focus_color", "CheckBox", TEXT)
	t.set_constant("h_separation", "CheckBox", 12)

	# Drop-down lists and their menus.
	t.set_stylebox("normal", "OptionButton", box(RAISED))
	t.set_stylebox("hover", "OptionButton", box(RAISED_HOVER))
	t.set_stylebox("pressed", "OptionButton", box(RAISED_HOVER))
	t.set_stylebox("focus", "OptionButton", box(Color(0, 0, 0, 0), 12, GOLD.darkened(0.2), 2))
	t.set_color("font_color", "OptionButton", TEXT)
	t.set_stylebox("panel", "PopupMenu", box(RAISED, 12, LINE, 1, 8, 8))
	t.set_stylebox("hover", "PopupMenu", box(GOLD, 8))
	t.set_color("font_color", "PopupMenu", TEXT)
	t.set_color("font_hover_color", "PopupMenu", BG)
	t.set_stylebox("panel", "PopupPanel", box(RAISED, 12, LINE, 1, 8, 8))
	t.set_stylebox("panel", "TooltipPanel", box(RAISED, 10, LINE, 1, 12, 8))
	t.set_color("font_color", "TooltipLabel", TEXT)
	t.set_font_size("font_size", "TooltipLabel", 16)

	# Slider.
	t.set_stylebox("slider", "HSlider", box(LINE, 4, Color(0, 0, 0, 0), 0, 0, 3))
	t.set_stylebox("grabber_area", "HSlider", box(GOLD, 4, Color(0, 0, 0, 0), 0, 0, 3))
	t.set_stylebox("grabber_area_highlight", "HSlider", box(GOLD, 4, Color(0, 0, 0, 0), 0, 0, 3))
	t.set_icon("grabber", "HSlider", _dot_icon(GOLD, 26))
	t.set_icon("grabber_highlight", "HSlider", _dot_icon(GOLD.lightened(0.15), 26))

	# Thin scroll bars.
	t.set_stylebox("scroll", "VScrollBar", box(Color(0, 0, 0, 0), 4, Color(0, 0, 0, 0), 0, 3, 0))
	t.set_stylebox("grabber", "VScrollBar", box(LINE, 4, Color(0, 0, 0, 0), 0, 3, 0))
	t.set_stylebox("grabber_highlight", "VScrollBar", box(MUTED, 4, Color(0, 0, 0, 0), 0, 3, 0))
	t.set_stylebox("grabber_pressed", "VScrollBar", box(GOLD, 4, Color(0, 0, 0, 0), 0, 3, 0))

	t.set_color("font_color", "Label", TEXT)
	t.set_stylebox("panel", "PanelContainer", box(CARD, 16, Color(0, 0, 0, 0), 0, 16, 14))
	return t


## A rounded box, filled gold with a dark tick mark when checked.
static func _tick_icon(checked: bool) -> ImageTexture:
	var n := 30
	var img := Image.create(n, n, false, Image.FORMAT_RGBA8)
	img.fill(Color(0, 0, 0, 0))
	var r := 7.0
	for y in n:
		for x in n:
			var inside := _in_round_rect(x + 0.5, y + 0.5, 1.0, 1.0, n - 1.0, n - 1.0, r)
			var inner := _in_round_rect(x + 0.5, y + 0.5, 3.0, 3.0, n - 3.0, n - 3.0, r - 2.0)
			if checked and inside:
				img.set_pixel(x, y, GOLD)
			elif inside and not inner:
				img.set_pixel(x, y, MUTED)
	if checked:
		# Tick: two strokes.
		_stroke(img, Vector2(8, 15.5), Vector2(13, 20.5), 2.4, BG)
		_stroke(img, Vector2(13, 20.5), Vector2(22.5, 10), 2.4, BG)
	return ImageTexture.create_from_image(img)


static func _dot_icon(c: Color, n: int) -> ImageTexture:
	var img := Image.create(n, n, false, Image.FORMAT_RGBA8)
	img.fill(Color(0, 0, 0, 0))
	var mid := (n - 1) / 2.0
	for y in n:
		for x in n:
			var d := Vector2(x - mid, y - mid).length()
			if d <= mid:
				img.set_pixel(x, y, Color(c, clampf(mid - d + 0.5, 0.0, 1.0)))
	return ImageTexture.create_from_image(img)


static func _in_round_rect(px: float, py: float, x0: float, y0: float, x1: float, y1: float, r: float) -> bool:
	var cx := clampf(px, x0 + r, x1 - r)
	var cy := clampf(py, y0 + r, y1 - r)
	return Vector2(px - cx, py - cy).length() <= r and px >= x0 and px <= x1 and py >= y0 and py <= y1


static func _stroke(img: Image, a: Vector2, b: Vector2, w: float, c: Color) -> void:
	for y in img.get_height():
		for x in img.get_width():
			var p := Vector2(x + 0.5, y + 0.5)
			var ab := b - a
			var t := clampf((p - a).dot(ab) / ab.length_squared(), 0.0, 1.0)
			var d := (a + ab * t - p).length()
			if d <= w / 2.0 + 0.5:
				var alpha := clampf(w / 2.0 + 0.5 - d, 0.0, 1.0)
				var old := img.get_pixel(x, y)
				img.set_pixel(x, y, old.lerp(c, alpha))
