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
var _title: Label
var _amount: Label
var _hud: Label
var _sparks: CPUParticles2D
var _chime: AudioStreamPlayer


func _ready() -> void:
	_load_settings()
	_place_window()
	_build()
	var args := OS.get_cmdline_user_args()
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
	_headline = _label(box, 14)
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
	_title.text = str(parts["title"])
	_title.autowrap_mode = TextServer.AUTOWRAP_OFF if _headline.visible else TextServer.AUTOWRAP_WORD_SMART
	var amount := int(parts["amount"])
	_amount.visible = amount > 0
	_amount.add_theme_color_override("font_color", c)
	_amount.text = "+%d %s" % [amount, parts["unit"]]
	_hud.text = "Now " + state.hud_text()
	_hud.visible = _headline.visible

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
