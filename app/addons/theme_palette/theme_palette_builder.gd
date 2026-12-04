@tool
class_name ThemePaletteBuilder
extends RefCounted
## Turns a ThemePalette into a complete Godot Theme: rounded buttons, text boxes, tick boxes,
## drop-downs, menus, tooltips, sliders, thin scroll bars, labels and panels. Nothing of
## Godot's grey default look is left. Rebuild and reassign `theme` after the palette changes.
##
##   theme = ThemePaletteBuilder.build(preload("res://my_palette.tres"))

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


static func build(p: ThemePalette) -> Theme:
	var t := Theme.new()
	t.default_font_size = p.font_size
	if p.font:
		t.default_font = weighted(p.font, p.body_weight)
	var r := p.corner_radius
	var bw := p.border_width
	var sh := p.shadow_size

	# Buttons (also tabs and chips: a pressed toggle turns gold).
	# A darker lower edge makes buttons look pressable.
	t.set_stylebox("normal", "Button", raised(box(p.raised, r), p.raised.darkened(0.35), sh))
	t.set_stylebox("hover", "Button", raised(box(p.raised_hover, r), p.raised.darkened(0.3), sh))
	t.set_stylebox("pressed", "Button", raised(box(p.accent, r), p.accent.darkened(0.3), sh))
	t.set_stylebox("hover_pressed", "Button", raised(box(p.accent.lightened(0.1), r), p.accent.darkened(0.25), sh))
	t.set_stylebox("disabled", "Button", box(p.surface, r))
	t.set_stylebox("focus", "Button", box(Color(0, 0, 0, 0), r, p.accent.darkened(0.2), 2))
	t.set_color("font_color", "Button", p.text)
	t.set_color("font_hover_color", "Button", p.text)
	t.set_color("font_pressed_color", "Button", p.background)
	t.set_color("font_hover_pressed_color", "Button", p.background)
	t.set_color("font_focus_color", "Button", p.text)
	t.set_color("font_disabled_color", "Button", p.muted)
	# Icons on buttons: white line icons tinted like the text, never bigger than the text.
	t.set_color("icon_normal_color", "Button", p.text)
	t.set_color("icon_hover_color", "Button", p.text)
	t.set_color("icon_focus_color", "Button", p.text)
	t.set_color("icon_pressed_color", "Button", p.background)
	t.set_color("icon_hover_pressed_color", "Button", p.background)
	t.set_color("icon_disabled_color", "Button", p.muted)
	t.set_constant("icon_max_width", "Button", int(p.font_size * 1.1))
	t.set_constant("h_separation", "Button", 8)

	# Text boxes.
	t.set_stylebox("normal", "LineEdit", box(p.field, r, p.line, bw, 14, 10))
	t.set_stylebox("focus", "LineEdit", box(Color(0, 0, 0, 0), r, p.accent, 2, 14, 10))
	t.set_stylebox("read_only", "LineEdit", box(p.surface, r, p.line, bw, 14, 10))
	t.set_color("font_color", "LineEdit", p.text)
	t.set_color("font_placeholder_color", "LineEdit", p.muted.darkened(0.15))
	t.set_color("caret_color", "LineEdit", p.accent)
	t.set_color("selection_color", "LineEdit", Color(p.accent, 0.35))

	# Tick boxes: our own boxes instead of Godot's icons.
	var plain := box(Color(0, 0, 0, 0), 10, Color(0, 0, 0, 0), 0, 6, 6)
	for s in ["normal", "hover", "pressed", "hover_pressed", "focus", "disabled"]:
		t.set_stylebox(s, "CheckBox", plain)
	t.set_icon("unchecked", "CheckBox", _tick_icon(p, false))
	t.set_icon("checked", "CheckBox", _tick_icon(p, true))
	t.set_icon("unchecked_disabled", "CheckBox", _tick_icon(p, false))
	t.set_icon("checked_disabled", "CheckBox", _tick_icon(p, true))
	t.set_color("font_color", "CheckBox", p.text)
	t.set_color("font_hover_color", "CheckBox", p.text)
	t.set_color("font_pressed_color", "CheckBox", p.text)
	t.set_color("font_hover_pressed_color", "CheckBox", p.text)
	t.set_color("font_focus_color", "CheckBox", p.text)
	t.set_constant("h_separation", "CheckBox", 12)

	# Drop-down lists and their menus.
	t.set_stylebox("normal", "OptionButton", box(p.raised, r))
	t.set_stylebox("hover", "OptionButton", box(p.raised_hover, r))
	t.set_stylebox("pressed", "OptionButton", box(p.raised_hover, r))
	t.set_stylebox("focus", "OptionButton", box(Color(0, 0, 0, 0), r, p.accent.darkened(0.2), 2))
	t.set_color("font_color", "OptionButton", p.text)
	t.set_stylebox("panel", "PopupMenu", box(p.raised, r, p.line, bw, 8, 8))
	t.set_stylebox("hover", "PopupMenu", box(p.accent, maxi(r - 4, 0)))
	t.set_color("font_color", "PopupMenu", p.text)
	t.set_color("font_hover_color", "PopupMenu", p.background)
	t.set_stylebox("panel", "PopupPanel", box(p.raised, r, p.line, bw, 8, 8))
	t.set_stylebox("panel", "TooltipPanel", box(p.raised, maxi(r - 2, 0), p.line, bw, 12, 8))
	t.set_color("font_color", "TooltipLabel", p.text)
	t.set_font_size("font_size", "TooltipLabel", 16)

	# Slider.
	t.set_stylebox("slider", "HSlider", box(p.line, 4, Color(0, 0, 0, 0), 0, 0, 3))
	t.set_stylebox("grabber_area", "HSlider", box(p.accent, 4, Color(0, 0, 0, 0), 0, 0, 3))
	t.set_stylebox("grabber_area_highlight", "HSlider", box(p.accent, 4, Color(0, 0, 0, 0), 0, 0, 3))
	t.set_icon("grabber", "HSlider", _dot_icon(p.accent, 26))
	t.set_icon("grabber_highlight", "HSlider", _dot_icon(p.accent.lightened(0.15), 26))

	# Thin scroll bars.
	t.set_stylebox("scroll", "VScrollBar", box(Color(0, 0, 0, 0), 4, Color(0, 0, 0, 0), 0, 3, 0))
	t.set_stylebox("grabber", "VScrollBar", box(p.line, 4, Color(0, 0, 0, 0), 0, 3, 0))
	t.set_stylebox("grabber_highlight", "VScrollBar", box(p.muted, 4, Color(0, 0, 0, 0), 0, 3, 0))
	t.set_stylebox("grabber_pressed", "VScrollBar", box(p.accent, 4, Color(0, 0, 0, 0), 0, 3, 0))

	t.set_color("font_color", "Label", p.text)
	# Label variations for scenes (Inspector > Theme Type Variation):
	# TitleLabel (accent, larger), HintLabel (muted, smaller), DisplayLabel (accent, very large),
	# WarningLabel / GoodLabel (bad / good colour, small).
	for v in [["TitleLabel", p.accent, p.font_size + 2], ["HintLabel", p.muted, p.font_size - 5],
			["DisplayLabel", p.accent, p.font_size * 3], ["WarningLabel", p.bad, p.font_size - 5],
			["GoodLabel", p.good, p.font_size - 5]]:
		t.set_type_variation(v[0], "Label")
		t.set_color("font_color", v[0], v[1])
		t.set_font_size("font_size", v[0], v[2])
	var bold := heading_font(p)
	if bold:
		t.set_font("font", "TitleLabel", bold)
		t.set_font("font", "DisplayLabel", bold)
	# Cards: a hair-line edge and a soft shadow so they float above the background.
	var card := box(p.surface, r + 4, Color(p.line, 0.6), 1 if bw > 0 else 0, 18, 16)
	if sh > 0:
		card.shadow_color = Color(0, 0, 0, 0.28)
		card.shadow_size = sh
		card.shadow_offset = Vector2(0, sh / 3.0)
	t.set_stylebox("panel", "PanelContainer", card)
	# Breathing room between stacked and side-by-side controls.
	t.set_constant("separation", "VBoxContainer", 10)
	t.set_constant("separation", "HBoxContainer", 10)
	return t


## The palette's font at heading weight (null without a font).
static func heading_font(p: ThemePalette) -> Font:
	if p.font == null:
		return null
	return weighted(p.font, p.heading_weight)


## `font` at a weight (works for variable fonts; other fonts stay as they are).
static func weighted(font: Font, weight: int) -> Font:
	var fv := FontVariation.new()
	fv.base_font = font
	fv.variation_opentype = {TextServerManager.get_primary_interface().name_to_tag("weight"): weight}
	return fv


## Gives a box a darker lower edge (3 px) and, with `shadow` > 0, a small drop shadow.
static func raised(sb: StyleBoxFlat, edge: Color, shadow: int) -> StyleBoxFlat:
	sb.border_color = edge
	sb.border_width_bottom = 3
	sb.content_margin_bottom += 3
	if shadow > 0:
		sb.shadow_color = Color(0, 0, 0, 0.18)
		sb.shadow_size = maxi(2, shadow / 3)
		sb.shadow_offset = Vector2(0, 1)
	return sb


## A rounded box, filled gold with a dark tick mark when checked.
static func _tick_icon(p: ThemePalette, checked: bool) -> ImageTexture:
	var n := 30
	var img := Image.create(n, n, false, Image.FORMAT_RGBA8)
	img.fill(Color(0, 0, 0, 0))
	var r := 7.0
	for y in n:
		for x in n:
			var inside := _in_round_rect(x + 0.5, y + 0.5, 1.0, 1.0, n - 1.0, n - 1.0, r)
			var inner := _in_round_rect(x + 0.5, y + 0.5, 3.0, 3.0, n - 3.0, n - 3.0, r - 2.0)
			if checked and inside:
				img.set_pixel(x, y, p.accent)
			elif inside and not inner:
				img.set_pixel(x, y, p.muted)
	if checked:
		# Tick: two strokes.
		_stroke(img, Vector2(8, 15.5), Vector2(13, 20.5), 2.4, p.background)
		_stroke(img, Vector2(13, 20.5), Vector2(22.5, 10), 2.4, p.background)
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
