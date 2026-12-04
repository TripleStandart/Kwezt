extends VBoxContainer
## "App look" and "Widget look" cards under More.
##
## App look: pick a ready-made look (res://ui/palettes/*.tres, editable in the Godot Inspector)
## or one you saved, change colours, corner rounding, border width and text size, and save
## looks under your own names (user://themes/<name>.json). When the core can store synced
## settings (core.set_setting), the look you apply also travels to your other devices.
##
## Widget look (Android only): colours, rounding and border width of the home-screen widgets,
## saved through the native helper as widget_style.json.

const KTheme := preload("res://ui/kwezt_theme.gd")
const PRESETS_DIR := "res://ui/palettes"
const LOOK_SETTING := "theme"
const WIDGET_KEYS := [["background", "Background"], ["text", "Text"], ["muted", "Dates and hints"],
	["accent", "Titles and highlights"], ["urgent", "Overdue"]]
const APP_KEYS := [["accent", "Highlights"], ["background", "Background"], ["surface", "Cards"],
	["raised", "Buttons"], ["text", "Text"], ["muted", "Hints"], ["good", "Rewards"], ["bad", "Warnings"]]

var main: Node = null
var native: Object = null
var core: Object = null
var draft: ThemePalette


## `host` is main.gd: it gives _card, _label, _button, _flash and rebuild_look.
func setup(host: Node, show_widgets: bool) -> void:
	main = host
	native = host.native
	core = host.core
	add_theme_constant_override("separation", 14)
	draft = KTheme.palette.duplicate(true)
	_build_app_look()
	if show_widgets:
		_build_widget_look()


# ------------------------------------------------------------------ app look

func _build_app_look() -> void:
	var c := _card("App look", "Colours, rounding and text size of the whole app. Pick a look, adjust it, save it under a name.")

	c.add_child(_small("Ready-made and saved looks"))
	var looks := HFlowContainer.new()
	looks.add_theme_constant_override("h_separation", 8)
	looks.add_theme_constant_override("v_separation", 8)
	c.add_child(looks)
	for p in presets():
		looks.add_child(_button(p.display_name, "Use the %s look." % p.display_name, _apply.bind(p)))
	for name in ThemePalette.list_saved(saved_dir()):
		var p := ThemePalette.load_json(saved_dir().path_join(name + ".json"), KTheme.DEFAULT_PALETTE)
		if p == null:
			continue
		looks.add_child(_button(p.display_name, "Use your saved look \"%s\". Long names are cut." % p.display_name, _apply.bind(p)))
		var del := _button("×", "Delete the saved look \"%s\"." % p.display_name, func():
			DirAccess.remove_absolute(saved_dir().path_join(name + ".json"))
			main.rebuild_look())
		del.custom_minimum_size = Vector2(44, 48)
		looks.add_child(del)

	var synced := _synced_look()
	if synced != null and synced.to_dict() != KTheme.palette.to_dict():
		c.add_child(_button("Use the look from your other device (%s)" % synced.display_name,
			"Another of your devices picked this look.", _apply.bind(synced)))

	var grid := _grid()
	c.add_child(grid)
	for pair in APP_KEYS:
		var key: String = pair[0]
		grid.add_child(_row_label(pair[1]))
		grid.add_child(_picker(draft.get(key), false, "the colour of " + String(pair[1]).to_lower(),
			func(col): draft.set(key, col)))
	grid.add_child(_row_label("Corner rounding"))
	grid.add_child(_slider(0, 30, draft.corner_radius, "0 = square corners, 30 = very round.",
		func(v): draft.corner_radius = int(v)))
	grid.add_child(_row_label("Border width"))
	grid.add_child(_slider(0, 6, draft.border_width, "Outline around text boxes and menus, in pixels (0 = none).",
		func(v): draft.border_width = int(v)))
	grid.add_child(_row_label("Text size"))
	grid.add_child(_slider(14, 30, draft.font_size, "Size of normal text. Default 20.",
		func(v): draft.font_size = int(v)))

	var row := _hrow()
	c.add_child(row)
	row.add_child(_button("Apply", "Use these colours now.", func(): _apply(draft)))
	row.add_child(_button("Reset", "Back to the Kwezt Night look.", func():
		KTheme.reset_active()
		_push_synced(KTheme.palette)
		main.rebuild_look()))

	var save_row := _hrow()
	c.add_child(save_row)
	var name_field := LineEdit.new()
	name_field.placeholder_text = "Name for this look"
	name_field.text = draft.display_name if not _is_preset_name(draft.display_name) else ""
	name_field.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	name_field.tooltip_text = "Type a name, then tap Save look."
	save_row.add_child(name_field)
	save_row.add_child(_button("Save look", "Keep this look under the name on the left.", func():
		var n := name_field.text.strip_edges()
		if n.is_empty():
			main._flash("Type a name for the look first", main.BAD)
			return
		draft.display_name = n
		save_look(draft)
		_apply(draft)))


## Built-in looks: every palette .tres in res://ui/palettes (add one there to add a look).
static func presets() -> Array[ThemePalette]:
	var out: Array[ThemePalette] = [KTheme.DEFAULT_PALETTE]
	for f in ResourceLoader.list_directory(PRESETS_DIR):
		if f.ends_with(".tres"):
			var p = load(PRESETS_DIR.path_join(f))
			if p is ThemePalette and p != KTheme.DEFAULT_PALETTE:
				out.append(p)
	return out


static func saved_dir() -> String:
	return KTheme.THEMES_DIR.path_join("saved")


static func save_look(p: ThemePalette) -> Error:
	return p.save_json(saved_dir().path_join(ThemePalette.file_name(p.display_name) + ".json"))


func _is_preset_name(n: String) -> bool:
	for p in presets():
		if p.display_name == n:
			return true
	return false


func _apply(p: ThemePalette) -> void:
	var copy := p.duplicate(true)
	KTheme.set_active(copy)
	_push_synced(copy)
	main.rebuild_look()


func _push_synced(p: ThemePalette) -> void:
	if core != null and core.has_method("set_setting"):
		core.set_setting(LOOK_SETTING, JSON.stringify(p.to_dict()))


func _synced_look() -> ThemePalette:
	if core == null or not core.has_method("setting"):
		return null
	var raw := str(core.setting(LOOK_SETTING))
	var d = JSON.parse_string(raw) if not raw.is_empty() else null
	return ThemePalette.from_dict(d, KTheme.DEFAULT_PALETTE) if d is Dictionary else null


# ------------------------------------------------------------------ widget look

## Defaults match WidgetStyle.kt.
func widget_defaults() -> Dictionary:
	var p := KTheme.palette
	return {"background": p.color("widget_background", Color(p.surface, 0.94)), "text": p.text,
		"muted": p.muted, "accent": p.accent, "urgent": p.bad, "radius": 20.0, "border_width": 1.0}


## The saved widget look on top of the defaults. Old files with "border": true/false still work.
func load_widget_look(saved_json: String) -> Dictionary:
	var look := widget_defaults()
	var saved = JSON.parse_string(saved_json) if not saved_json.is_empty() else null
	if saved is Dictionary:
		for pair in WIDGET_KEYS:
			if saved.has(pair[0]):
				look[pair[0]] = _from_argb(int(saved[pair[0]]))
		look["radius"] = float(saved.get("radius", look["radius"]))
		if saved.has("border_width"):
			look["border_width"] = float(saved["border_width"])
		elif saved.has("border"):
			look["border_width"] = 1.0 if bool(saved["border"]) else 0.0
	return look


static func widget_json(look: Dictionary) -> String:
	var out := {"radius": look["radius"], "border_width": look["border_width"],
		"border": float(look["border_width"]) > 0.0}
	for pair in WIDGET_KEYS:
		out[pair[0]] = (look[pair[0]] as Color).to_argb32()
	return JSON.stringify(out)


func _build_widget_look() -> void:
	var look := load_widget_look(str(native.readWidgetStyle()) if native else "")
	var c := _card("Widget look", "Colours, corner rounding and border of every Kwezt widget on your home screen.")
	var preview := PanelContainer.new()
	var psb := StyleBoxFlat.new()
	psb.set_content_margin_all(14)
	preview.add_theme_stylebox_override("panel", psb)
	var pcol := VBoxContainer.new()
	preview.add_child(pcol)
	var ptitle: Label = main._label("Up next", KTheme.GOLD, 18)
	var prow: Label = main._label("14:00  Dentist", KTheme.TEXT, 16)
	var purgent: Label = main._label("Overdue  Tax return", KTheme.BAD, 16)
	var pmuted: Label = main._label("Fri  Bins out", KTheme.MUTED, 16)
	for l in [ptitle, prow, purgent, pmuted]:
		pcol.add_child(l)
	c.add_child(preview)
	var redraw := func():
		psb.bg_color = look["background"]
		psb.set_corner_radius_all(int(look["radius"]))
		psb.border_color = Color(look["accent"], 0.33)
		psb.set_border_width_all(int(look["border_width"]))
		ptitle.add_theme_color_override("font_color", look["accent"])
		prow.add_theme_color_override("font_color", look["text"])
		purgent.add_theme_color_override("font_color", look["urgent"])
		pmuted.add_theme_color_override("font_color", look["muted"])
	redraw.call()
	var grid := _grid()
	c.add_child(grid)
	var pickers := {}
	for pair in WIDGET_KEYS:
		var key: String = pair[0]
		grid.add_child(_row_label(pair[1]))
		var pick := _picker(look[key], key == "background", "the %s colour" % String(pair[1]).to_lower(),
			func(col): look[key] = col; redraw.call())
		pickers[key] = pick
		grid.add_child(pick)
	grid.add_child(_row_label("Corner rounding"))
	grid.add_child(_slider(0, 40, look["radius"], "0 = square corners, 40 = very round.",
		func(v): look["radius"] = v; redraw.call()))
	grid.add_child(_row_label("Border width"))
	grid.add_child(_slider(0, 6, look["border_width"], "Outline around each widget, 0 = none.",
		func(v): look["border_width"] = v; redraw.call()))
	var row := _hrow()
	c.add_child(row)
	row.add_child(_button("Apply to widgets", "Save this look and redraw all Kwezt widgets.", func():
		native.setWidgetStyle(widget_json(look))
		main._flash("Widget look saved", KTheme.GOOD)))
	row.add_child(_button("Match app", "Use the app's current colours for the widgets.", func():
		var d := widget_defaults()
		for pair in WIDGET_KEYS:
			look[pair[0]] = d[pair[0]]
			pickers[pair[0]].color = d[pair[0]]
		redraw.call()))
	row.add_child(_button("Reset", "Back to the Kwezt colours.", func():
		native.setWidgetStyle("{}")
		main._refresh()))


# ------------------------------------------------------------------ small helpers

func _card(title: String, tip: String) -> VBoxContainer:
	var v: VBoxContainer = main._card(title, tip)
	# main._card adds the card to the page; move it into this box so the cards stay together.
	var panel := v.get_parent()
	panel.get_parent().remove_child(panel)
	add_child(panel)
	return v


func _small(text: String) -> Label:
	return main._label(text, KTheme.MUTED, 15)


## A label for the left column of a two-column grid. It never wraps: wrapping labels in a
## grid get zero width and show one letter per line (bug in 0.9-0.10 widget look).
func _row_label(text: String) -> Label:
	var l: Label = main._label(text, KTheme.TEXT, 16)
	l.autowrap_mode = TextServer.AUTOWRAP_OFF
	l.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return l


func _grid() -> GridContainer:
	var g := GridContainer.new()
	g.columns = 2
	g.add_theme_constant_override("h_separation", 12)
	g.add_theme_constant_override("v_separation", 8)
	return g


func _hrow() -> HFlowContainer:
	var r := HFlowContainer.new()
	r.add_theme_constant_override("h_separation", 10)
	r.add_theme_constant_override("v_separation", 8)
	return r


func _button(text: String, tip: String, cb: Callable) -> Button:
	return main._button(text, tip, cb)


func _picker(col: Color, alpha: bool, what: String, cb: Callable) -> ColorPickerButton:
	var pick := ColorPickerButton.new()
	pick.color = col
	pick.edit_alpha = alpha
	pick.custom_minimum_size = Vector2(120, 40)
	pick.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	pick.tooltip_text = "Tap to choose %s." % what
	pick.color_changed.connect(cb)
	return pick


func _slider(lo: float, hi: float, value: float, tip: String, cb: Callable) -> HSlider:
	var s := HSlider.new()
	s.min_value = lo
	s.max_value = hi
	s.step = 1
	s.value = value
	s.custom_minimum_size = Vector2(160, 40)
	s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	s.tooltip_text = tip
	s.value_changed.connect(cb)
	return s


static func _from_argb(v: int) -> Color:
	return Color8((v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF, (v >> 24) & 0xFF)
