extends Control
## Kwezt desktop overlay. Starts `kwezt-games watch --feed`, then draws its banners (4 s, top
## centre) and a small HUD (top right) over whatever is on screen. The window is transparent
## and click-through, so games keep every click. It never opens anything on its own.
##
## Settings (optional) in overlay.json in the Kwezt data folder: {"hud": true, "corner": "top_right"}.
## Exclusive-fullscreen games hide desktop windows; there RetroArch's own banners still show.

var state := OverlayState.new()
var _pipe: FileAccess
var _err: FileAccess
var _pending := ""
var _pid := -1
var _hud: Label
var _banner: PanelContainer
var _banner_label: Label
var _showing := false
var _settings := {"hud": true, "corner": "top_right"}


func _ready() -> void:
	_load_settings()
	_fit_to_screen()
	_build()
	_start_feed()


func _fit_to_screen() -> void:
	var w := get_window()
	var rect := DisplayServer.screen_get_usable_rect(DisplayServer.window_get_current_screen())
	w.position = rect.position
	w.size = rect.size
	# Only a 1-pixel corner accepts the mouse; every other click goes to the game below.
	DisplayServer.window_set_mouse_passthrough(PackedVector2Array([Vector2(0, 0), Vector2(1, 0), Vector2(0, 1)]))


func _build() -> void:
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE

	_hud = Label.new()
	_hud.add_theme_font_size_override("font_size", 18)
	_hud.add_theme_color_override("font_color", Color(1, 1, 1, 0.85))
	_hud.add_theme_color_override("font_outline_color", Color(0, 0, 0, 0.8))
	_hud.add_theme_constant_override("outline_size", 6)
	_hud.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_hud.visible = bool(_settings.get("hud", true))
	add_child(_hud)

	_banner = PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(0.086, 0.078, 0.122, 0.92)
	sb.set_corner_radius_all(14)
	sb.set_content_margin_all(18)
	sb.border_width_bottom = 4
	_banner.add_theme_stylebox_override("panel", sb)
	_banner.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_banner.visible = false
	_banner_label = Label.new()
	_banner_label.add_theme_font_size_override("font_size", 26)
	_banner_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_banner.add_child(_banner_label)
	add_child(_banner)
	_update_hud()


func _load_settings() -> void:
	var path := _data_dir().path_join("overlay.json")
	if FileAccess.file_exists(path):
		var v = JSON.parse_string(FileAccess.get_file_as_string(path))
		if typeof(v) == TYPE_DICTIONARY:
			_settings.merge(v, true)


func _data_dir() -> String:
	var env := OS.get_environment("KWEZT_DATA_DIR")
	return env if env != "" else OS.get_data_dir().path_join("kwezt")


func _games_cmd() -> String:
	var exe := "kwezt-games.exe" if OS.get_name() == "Windows" else "kwezt-games"
	var beside := OS.get_executable_path().get_base_dir().path_join(exe)
	return beside if FileAccess.file_exists(beside) else exe


func _start_feed() -> void:
	var info := OS.execute_with_pipe(_games_cmd(), PackedStringArray(["watch", "--feed"]), false)
	if info.is_empty():
		state.queue.append({"text": "Kwezt overlay: kwezt-games not found. Put it next to the overlay or in your PATH.", "kind": "bane"})
		_next_banner()
		return
	_pid = int(info["pid"])
	_pipe = info["stdio"]
	_err = info["stderr"]
	var t := Timer.new()
	t.wait_time = 0.2
	t.autostart = true
	t.timeout.connect(_poll_feed)
	add_child(t)


## The pipe does not block: a timer reads what is there 5 times a second, splits it into whole
## lines and applies them. Cheap enough that idle CPU stays near zero.
func _poll_feed() -> void:
	if _pipe == null:
		return
	var chunk := _pipe.get_buffer(65536)
	# Keep reading stderr too: a pipe Godot let go of would close and stop kwezt-games.
	_err.get_buffer(65536)
	if not chunk.is_empty():
		_pending += chunk.get_string_from_utf8()
		var lines := _pending.split("\n")
		_pending = lines[lines.size() - 1]
		for i in lines.size() - 1:
			if lines[i].strip_edges() != "":
				_on_line(lines[i])
	elif not OS.is_process_running(_pid):
		_pipe = null
		_on_feed_ended()


func _on_line(line: String) -> void:
	if state.apply_line(line):
		_update_hud()
		if not _showing:
			_next_banner()


func _on_feed_ended() -> void:
	state.queue.append({"text": "Kwezt overlay stopped: kwezt-games watch ended.", "kind": "bane"})
	if not _showing:
		_next_banner()


func _update_hud() -> void:
	_hud.text = state.hud_text()
	_hud.reset_size()
	var vp := get_viewport_rect().size
	var margin := 16.0
	match str(_settings.get("corner", "top_right")):
		"top_left":
			_hud.position = Vector2(margin, margin)
		"bottom_left":
			_hud.position = Vector2(margin, vp.y - _hud.size.y - margin)
		"bottom_right":
			_hud.position = Vector2(vp.x - _hud.size.x - margin, vp.y - _hud.size.y - margin)
		_:
			_hud.position = Vector2(vp.x - _hud.size.x - margin, margin)


func _next_banner() -> void:
	if state.queue.is_empty():
		_showing = false
		return
	_showing = true
	var b: Dictionary = state.queue.pop_front()
	var c := OverlayState.color_for(str(b["kind"]))
	(_banner.get_theme_stylebox("panel") as StyleBoxFlat).border_color = c
	_banner_label.add_theme_color_override("font_color", c)
	_banner_label.text = str(b["text"])
	_banner.reset_size()
	_banner.position = Vector2((get_viewport_rect().size.x - _banner.size.x) / 2.0, 48)
	_banner.visible = true
	_banner.modulate.a = 0.0
	var tw := create_tween()
	tw.tween_property(_banner, "modulate:a", 1.0, 0.25)
	tw.tween_interval(OverlayState.BANNER_SECONDS)
	tw.tween_property(_banner, "modulate:a", 0.0, 0.4)
	tw.tween_callback(func():
		_banner.visible = false
		_next_banner())


func _exit_tree() -> void:
	if _pid > 0:
		OS.kill(_pid)
