extends Control
## Kwezt desktop overlay: a short-lived banner window.
##
## `kwezt-games watch --overlay` starts this program only when something happens, passing the
## banners as `-- --show <hex of JSON>`. It shows them one after another at the top of the
## screen, then quits. So no window sits over your game the rest of the time: an invisible
## full-screen window on top makes the desktop blend every frame and can slow games down.
##
## Started with no arguments (double-click, or the old autostart entry) it turns the overlay on
## with `kwezt-games overlay start`, shows a short "on" banner and quits.
##
## The window is transparent and click-through, so games keep every click. Settings (optional)
## in overlay.json in the Kwezt data folder: {"sound": true}.
## Exclusive-fullscreen games hide desktop windows; there RetroArch's own banners still show.

const WIDTH := 640
const HEIGHT := 190

var state := OverlayState.new()
var _settings := {"sound": true}
var _panel: PanelContainer
var _style: StyleBoxFlat
var _headline: Label
var _icon: TextureRect
var _title: Label
var _amount: Label
var _hud: Label
var _sparks: CPUParticles2D
var _chime: AudioStreamPlayer


func _ready() -> void:
	_load_settings()
	var args := OS.get_cmdline_user_args()
	var h := args.find("--hud")
	if h >= 0 and h + 1 < args.size():
		_start_hud(args[h + 1])
		return
	_place_window()
	_build()
	var i := args.find("--show")
	if i >= 0 and i + 1 < args.size():
		if not state.apply_show(args[i + 1]):
			get_tree().quit(1)
			return
	else:
		_turn_on()
	var shot := OS.get_environment("KWEZT_OVERLAY_SHOT")
	if shot != "":
		get_tree().create_timer(1.3).timeout.connect(func(): get_viewport().get_texture().get_image().save_png(shot))
	_next_banner()


func _turn_on() -> void:
	var exe := "kwezt-games.exe" if OS.get_name() == "Windows" else "kwezt-games"
	var beside := OS.get_executable_path().get_base_dir().path_join(exe)
	var cmd := beside if FileAccess.file_exists(beside) else exe
	var out := []
	var code := OS.execute(cmd, PackedStringArray(["overlay", "start"]), out, true)
	if code == 0:
		state.queue.append({"text": "Kwezt overlay is on. Banners appear here when you finish or miss a quest.", "kind": "info"})
	else:
		state.queue.append({"text": "Kwezt overlay: kwezt-games not found. Put it next to the overlay.", "kind": "bane"})


func _place_window() -> void:
	var w := get_window()
	var rect := DisplayServer.screen_get_usable_rect(DisplayServer.get_primary_screen())
	w.size = Vector2i(WIDTH, HEIGHT)
	w.position = rect.position + Vector2i((rect.size.x - WIDTH) / 2, 24)
	# Only a 1-pixel corner accepts the mouse; every other click goes to the game below.
	DisplayServer.window_set_mouse_passthrough(PackedVector2Array([Vector2(0, 0), Vector2(1, 0), Vector2(0, 1)]))


func _build() -> void:
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE

	_panel = PanelContainer.new()
	_style = StyleBoxFlat.new()
	_style.bg_color = Color(0.075, 0.067, 0.11, 0.94)
	_style.set_corner_radius_all(18)
	_style.content_margin_left = 28
	_style.content_margin_right = 28
	_style.content_margin_top = 14
	_style.content_margin_bottom = 14
	_style.set_border_width_all(2)
	_style.border_width_bottom = 4
	_style.shadow_size = 0
	_panel.add_theme_stylebox_override("panel", _style)
	_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_panel.modulate.a = 0.0
	add_child(_panel)

	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 2)
	box.alignment = BoxContainer.ALIGNMENT_CENTER
	_panel.add_child(box)
	var top := HBoxContainer.new()
	top.alignment = BoxContainer.ALIGNMENT_CENTER
	top.add_theme_constant_override("separation", 8)
	top.mouse_filter = Control.MOUSE_FILTER_IGNORE
	box.add_child(top)
	_icon = OverlayIcons.rect("flag", 22, Color.WHITE)
	top.add_child(_icon)
	_headline = _label(top, 14)
	_title = _label(box, 24)
	_title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	_title.custom_minimum_size.x = WIDTH - 120
	_amount = _label(box, 34)
	_hud = _label(box, 13)
	_hud.add_theme_color_override("font_color", Color(1, 1, 1, 0.6))

	_sparks = CPUParticles2D.new()
	_sparks.emitting = false
	_sparks.one_shot = true
	_sparks.amount = 40
	_sparks.lifetime = 1.0
	_sparks.explosiveness = 0.95
	_sparks.direction = Vector2(0, -1)
	_sparks.spread = 180.0
	_sparks.initial_velocity_min = 120.0
	_sparks.initial_velocity_max = 260.0
	_sparks.gravity = Vector2(0, 260)
	_sparks.scale_amount_min = 2.0
	_sparks.scale_amount_max = 4.5
	var fade := Gradient.new()
	fade.set_color(0, Color(1, 0.9, 0.55, 1))
	fade.set_color(1, Color(1, 0.6, 0.2, 0))
	_sparks.color_ramp = fade
	add_child(_sparks)

	_chime = AudioStreamPlayer.new()
	_chime.stream = _make_chime()
	_chime.volume_db = -10.0
	add_child(_chime)


func _label(parent: Node, size: int) -> Label:
	var l := Label.new()
	l.add_theme_font_size_override("font_size", size)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	l.mouse_filter = Control.MOUSE_FILTER_IGNORE
	parent.add_child(l)
	return l


func _load_settings() -> void:
	var env := OS.get_environment("KWEZT_DATA_DIR")
	var dir := env if env != "" else OS.get_data_dir().path_join("kwezt")
	var path := dir.path_join("overlay.json")
	if FileAccess.file_exists(path):
		var v = JSON.parse_string(FileAccess.get_file_as_string(path))
		if typeof(v) == TYPE_DICTIONARY:
			_settings.merge(v, true)


func _next_banner() -> void:
	if state.queue.is_empty():
		get_tree().quit()
		return
	var b: Dictionary = state.queue.pop_front()
	var kind := str(b["kind"])
	var reward := kind == "done" or kind == "bonus"
	var c := OverlayState.color_for(kind)
	var parts := OverlayState.split_banner(str(b["text"]))

	_style.border_color = c
	_style.shadow_color = Color(c, 0.35)
	_style.shadow_size = 16 if reward else 0
	_headline.text = str(parts["headline"])
	_headline.visible = _headline.text != ""
	_headline.add_theme_color_override("font_color", c)
	_icon.texture = OverlayIcons.texture(OverlayIcons.for_kind(kind), 22)
	_icon.modulate = c
	_title.text = str(parts["title"])
	_title.autowrap_mode = TextServer.AUTOWRAP_OFF if _headline.visible else TextServer.AUTOWRAP_WORD_SMART
	# Cutting with "…" while wrapping hides the whole text (the label starts 0 px high).
	_title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS if _headline.visible else TextServer.OVERRUN_NO_TRIMMING
	var amount := int(parts["amount"])
	_amount.visible = amount > 0
	_amount.add_theme_color_override("font_color", c)
	_amount.text = "+%d %s" % [amount, parts["unit"]]
	_hud.text = "Now " + state.hud_text()
	_hud.visible = _headline.visible

	# A wrapping label only knows its height after one layout pass.
	await get_tree().process_frame
	_panel.reset_size()
	_panel.size.x = maxf(_panel.size.x, 360.0)
	_panel.position = (Vector2(WIDTH, HEIGHT) - _panel.size) / 2.0
	_panel.pivot_offset = _panel.size / 2.0

	var tw := create_tween()
	if reward:
		# Rewards feel bigger than losses: a pop, sparks, the Favor counting up and a soft chime.
		_panel.scale = Vector2(0.6, 0.6)
		tw.set_parallel(true)
		tw.tween_property(_panel, "modulate:a", 1.0, 0.18)
		tw.tween_property(_panel, "scale", Vector2.ONE, 0.45).set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)
		if amount > 0:
			tw.tween_method(func(v: float): _amount.text = "+%d %s" % [int(round(v)), parts["unit"]], 0.0, float(amount), 0.8).set_delay(0.15).set_ease(Tween.EASE_OUT)
		tw.set_parallel(false)
		_sparks.position = Vector2(WIDTH / 2.0, HEIGHT / 2.0)
		_sparks.color = c
		_sparks.restart()
		if bool(_settings.get("sound", true)):
			_chime.play()
	else:
		_panel.scale = Vector2.ONE
		tw.tween_property(_panel, "modulate:a", 1.0, 0.25)
	tw.tween_interval(OverlayState.BANNER_SECONDS)
	tw.tween_property(_panel, "modulate:a", 0.0, 0.4)
	tw.tween_callback(_next_banner)


## A soft three-note chime (C, E, G), made in code so the overlay ships no sound files.
func _make_chime() -> AudioStreamWAV:
	var rate := 22050
	var notes := [1046.5, 1318.5, 1568.0]
	var length := int(rate * 0.75)
	var data := PackedByteArray()
	data.resize(length * 2)
	for i in length:
		var t := float(i) / rate
		var v := 0.0
		for n in notes.size():
			var start := n * 0.08
			if t >= start:
				var u := t - start
				v += sin(TAU * notes[n] * u) * exp(-u * 6.0) * 0.28
		data.encode_s16(i * 2, int(clampf(v, -1.0, 1.0) * 32767.0))
	var s := AudioStreamWAV.new()
	s.format = AudioStreamWAV.FORMAT_16_BITS
	s.mix_rate = rate
	s.stereo = false
	s.data = data
	return s


# ---------------------------------------------------------------------------------------------
# HUD mode (`-- --hud <hud.json>`): a small always-on-top panel in the top-right corner with
# Favor, Debt (and how close the game lock is), the lock itself and the most urgent tasks.
# kwezt-games writes hud.json when something changes; the panel reads it once a second (only
# when its time stamp moved) and closes when the background helper stops.

const HUD_WIDTH := 300
var _hud_path := ""
var _hud_stamp := 0
var _hud_box: VBoxContainer
var _hud_panel: PanelContainer
var _helper_pid := -1


func _start_hud(path: String) -> void:
	_hud_path = path
	var pid_file := path.get_base_dir().path_join("overlay.pid")
	if FileAccess.file_exists(pid_file):
		_helper_pid = FileAccess.get_file_as_string(pid_file).strip_edges().to_int()
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_hud_panel = PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(0.075, 0.067, 0.11, 0.82)
	sb.set_corner_radius_all(12)
	sb.set_content_margin_all(12)
	sb.border_width_left = 3
	sb.border_color = Color(0.95, 0.72, 0.29)
	_hud_panel.add_theme_stylebox_override("panel", sb)
	_hud_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_hud_panel.custom_minimum_size.x = HUD_WIDTH
	add_child(_hud_panel)
	_hud_box = VBoxContainer.new()
	_hud_box.add_theme_constant_override("separation", 4)
	_hud_panel.add_child(_hud_box)
	var t := Timer.new()
	t.wait_time = 1.0
	t.autostart = true
	t.timeout.connect(_hud_tick)
	add_child(t)
	_hud_tick()
	var shot := OS.get_environment("KWEZT_OVERLAY_SHOT")
	if shot != "":
		get_tree().create_timer(1.5).timeout.connect(func(): get_viewport().get_texture().get_image().save_png(shot))


func _hud_tick() -> void:
	if _helper_pid > 0 and not OS.is_process_running(_helper_pid):
		get_tree().quit()
		return
	var stamp := FileAccess.get_modified_time(_hud_path) if FileAccess.file_exists(_hud_path) else 0
	if stamp == _hud_stamp:
		return
	_hud_stamp = stamp
	var json := JSON.new()
	if json.parse(FileAccess.get_file_as_string(_hud_path)) != OK or typeof(json.data) != TYPE_DICTIONARY:
		return
	_render_hud(json.data)


func _render_hud(d: Dictionary) -> void:
	for c in _hud_box.get_children():
		c.queue_free()
	var favor := int(d.get("favor", 0))
	var debt := int(d.get("debt", 0))
	var limit := maxi(1, int(d.get("debt_limit", 100)))
	var top := HBoxContainer.new()
	top.add_theme_constant_override("separation", 6)
	_hud_box.add_child(top)
	var green := OverlayState.color_for("done")
	top.add_child(OverlayIcons.rect("favor", 20, green))
	var fl := _hud_label(top, "%d Favor" % favor, 22, green)
	fl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var dcol := OverlayState.color_for("bane") if debt > 0 else Color(1, 1, 1, 0.5)
	top.add_child(OverlayIcons.rect("debt", 16, dcol))
	_hud_label(top, "%d Debt" % debt, 18, dcol)
	# How close the game lock is: a thin bar that turns red near the limit.
	var ratio := float(debt) / limit
	var dc := Color(0.55, 0.8, 0.55) if ratio < 0.5 else (Color(0.95, 0.72, 0.29) if ratio < 0.8 else Color(0.93, 0.38, 0.38))
	_hud_box.add_child(_hud_bar(limit, mini(debt, limit), dc, 6))
	var locked = d.get("locked")
	if locked != null:
		_hud_row("lock", "GAMES LOCKED  ·  lock at %d Debt" % limit, 14, OverlayState.color_for("bane"))
	elif bool(d.get("playtime_mode", false)):
		_hud_row("clock", OverlayState.format_secs(int(d.get("playtime_secs", 0))) + " playtime left", 14, Color(1, 1, 1, 0.75))
	else:
		_hud_row("unlock", "Games unlocked  ·  lock at %d Debt" % limit, 13, Color(1, 1, 1, 0.55))
	# Buffs from the rewards rules: what makes the next task worth more.
	var gold := Color(0.98, 0.8, 0.35)
	var buffs: Array = []
	if d.get("bounty") != null:
		buffs.append(["target", "Bounty: %s  +50 %%" % str(d["bounty"])])
	var combo := int(d.get("combo", 0))
	if combo > 0:
		var left = d.get("combo_left_min")
		var cl := "Combo ×%d  ·  next +%d %%" % [combo, int(d.get("combo_next_pct", 0))]
		if left != null:
			cl += "  ·  %d min left" % int(left)
		buffs.append(["bolt", cl])
	var cards: Array[String] = []
	if int(d.get("momentum", 0)) > 0:
		cards.append("Momentum ×%d" % int(d["momentum"]))
	if int(d.get("double", 0)) > 0:
		cards.append("Double ×%d" % int(d["double"]))
	if not cards.is_empty():
		buffs.append(["cards", "  ·  ".join(cards)])
	if not buffs.is_empty():
		_hud_label(_hud_box, "BUFFS", 12, Color(1, 1, 1, 0.5))
		for b in buffs:
			_hud_row(b[0], b[1], 14, gold)
	var tasks: Array = d.get("tasks", [])
	if not tasks.is_empty():
		_hud_label(_hud_box, "NEXT UP", 12, Color(1, 1, 1, 0.5))
	for t in tasks:
		var urg := str(t.get("urgency", ""))
		var col := OverlayState.color_for("bane") if urg == "overdue" else (OverlayState.color_for("done") if urg == "today" else Color(1, 1, 1, 0.85))
		var line := str(t.get("title", ""))
		if t.get("time") != null:
			line += "  " + str(t["time"])
		if urg == "overdue":
			line += "  (overdue)"
		_hud_row("alert" if urg == "overdue" else "dot", line, 15, col)
	if d.has("level"):
		var lv := int(d.get("level", 1))
		var floor_xp := int(d.get("level_floor", 0))
		var next_xp := int(d.get("level_next", floor_xp + 1))
		var xp := int(d.get("xp", 0))
		_hud_row("crown", "Level %d  ·  %s  ·  %d / %d XP" % [lv, str(d.get("level_title", "")), xp, next_xp], 12, Color(1, 1, 1, 0.6))
		_hud_box.add_child(_hud_bar(maxi(1, next_xp - floor_xp), clampi(xp - floor_xp, 0, next_xp - floor_xp), Color(0.62, 0.55, 0.95), 4))
	await get_tree().process_frame
	_hud_panel.reset_size()
	var w := get_window()
	var rect := DisplayServer.screen_get_usable_rect(DisplayServer.get_primary_screen())
	var size := Vector2i(_hud_panel.size) + Vector2i(2, 2)
	w.size = size
	w.position = rect.position + Vector2i(rect.size.x - size.x - 16, 16)
	DisplayServer.window_set_mouse_passthrough(PackedVector2Array([Vector2(0, 0), Vector2(1, 0), Vector2(0, 1)]))


## One HUD line: an icon, then text cut with "…" if it is too long.
func _hud_row(icon: String, text: String, size: int, color: Color) -> Label:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 6)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_hud_box.add_child(row)
	row.add_child(OverlayIcons.rect(icon, size + 2, color))
	var l := _hud_label(row, text, size, color)
	l.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	l.custom_minimum_size.x = HUD_WIDTH - 24 - size - 8
	l.clip_text = true
	return l


func _hud_bar(max_v: int, value: int, color: Color, height: int) -> ProgressBar:
	var bar := ProgressBar.new()
	bar.show_percentage = false
	bar.custom_minimum_size = Vector2(HUD_WIDTH - 24, height)
	bar.max_value = max_v
	bar.value = value
	var bg := StyleBoxFlat.new()
	bg.bg_color = Color(1, 1, 1, 0.12)
	bg.set_corner_radius_all(3)
	var fg := StyleBoxFlat.new()
	fg.bg_color = color
	fg.set_corner_radius_all(3)
	bar.add_theme_stylebox_override("background", bg)
	bar.add_theme_stylebox_override("fill", fg)
	bar.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return bar


func _hud_label(parent: Node, text: String, size: int, color: Color) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", color)
	l.mouse_filter = Control.MOUSE_FILTER_IGNORE
	parent.add_child(l)
	return l
