extends Control
## Kwezt spike 1: journal screen that measures its own start-up time and shows
## what the native Android quick-capture tile saved. Built in code so the scene
## stays tiny (fast to load) and easy to read.

const JOURNAL_BUDGET_MS := 1500
const CAPTURE_BUDGET_MS := 300
const STARTUP_LOG := "user://startup_log.jsonl"   # used on desktop only

const BG := Color("16141f")
const CARD := Color("221f2e")
const GOLD := Color("f2b84b")
const TEXT := Color("ece8f5")
const MUTED := Color("9a94ad")
const GOOD := Color("7bd88f")
const BAD := Color("ff7a7a")

var native: Object = null
var startup_label: RichTextLabel
var history_label: RichTextLabel
var capture_label: RichTextLabel
var inbox_box: VBoxContainer
var banner: PanelContainer
var scroll: ScrollContainer


func _ready() -> void:
	if Engine.has_singleton("KweztNative"):
		native = Engine.get_singleton("KweztNative")
	_build_ui()
	_refresh_inbox()
	# Wait until the first frame of this screen has really been drawn, then stop the clock.
	await RenderingServer.frame_post_draw
	_record_startup()


func _notification(what: int) -> void:
	if what == NOTIFICATION_APPLICATION_FOCUS_IN or what == NOTIFICATION_APPLICATION_RESUMED:
		if inbox_box:
			_refresh_inbox()


# ------------------------------------------------------------------ start-up timing

func _record_startup() -> void:
	var lines: Array[String] = []
	var history: Array = []
	if native:
		var t: Dictionary = JSON.parse_string(native.markJournalReady())
		var total: int = int(t.get("total_ms", -1))
		var cold: bool = t.get("cold", false)
		lines.append(_verdict("Journal ready", total, JOURNAL_BUDGET_MS) + ("" if cold else "  [color=#%s](warm start, measured from screen open)[/color]" % MUTED.to_html(false)))
		lines.append(_muted("Process start → app screen created: %s ms" % _fmt(t.get("process_to_activity_ms"))))
		lines.append(_muted("Godot engine set up: %s ms" % _fmt(t.get("process_to_setup_ms"))))
		lines.append(_muted("First engine frame: %s ms" % _fmt(t.get("process_to_first_gl_frame_ms"))))
		if t.has("tap_to_process_ms"):
			lines.append(_muted("Tap → process started (Android 13+): %s ms" % _fmt(t.get("tap_to_process_ms"))))
		history = _parse_lines(native.readStartupLog())
	else:
		var total := Time.get_ticks_msec()
		lines.append(_verdict("Journal ready", total, JOURNAL_BUDGET_MS))
		lines.append(_muted("Measured from engine start (%s). Android also counts process start." % OS.get_name()))
		_append_line(STARTUP_LOG, {"total_ms": total, "cold": true, "at": Time.get_unix_time_from_system()})
		history = _parse_lines(_read_text(STARTUP_LOG))
	startup_label.text = "\n".join(lines)
	_show_history(history)


func _show_history(entries: Array) -> void:
	var cold_times: Array[int] = []
	for e in entries:
		if e is Dictionary and e.get("cold", false):
			cold_times.append(int(e.get("total_ms", 0)))
	if cold_times.is_empty():
		history_label.text = _muted("No cold starts recorded yet. Close the app fully and open it again.")
		return
	var recent := cold_times.slice(-10)
	history_label.text = _muted("Cold starts recorded: %d · median of last %d: %d ms · best: %d ms" % [
		cold_times.size(), recent.size(), _median(recent), recent.min()])


# ------------------------------------------------------------------ inbox and capture

func _refresh_inbox() -> void:
	for child in inbox_box.get_children():
		child.queue_free()
	if native == null:
		capture_label.text = _muted("The quick-capture tile is Android only. On this computer the screen only measures start-up time.")
		inbox_box.add_child(_label("Nothing here on desktop yet.", MUTED))
		return

	var timings := _parse_lines(native.readCaptureTimings())
	if timings.is_empty():
		capture_label.text = _muted("No captures yet. Add the Kwezt tile to Quick Settings, or the Kwezt widget to your home screen, and tap it.")
	else:
		var last: Dictionary = timings[-1]
		var window_times: Array[int] = []
		for t in timings.slice(-10):
			window_times.append(int(t.get("window_ms", 0)))
		var text := _verdict("Last capture ready to type", int(last.get("window_ms", -1)), CAPTURE_BUDGET_MS)
		if last.has("ime_ms"):
			text += "\n" + _muted("Keyboard fully up: %s ms" % _fmt(last.get("ime_ms")))
		text += "\n" + _muted("Captures timed: %d · median of last %d: %d ms" % [timings.size(), window_times.size(), _median(window_times)])
		capture_label.text = text

	var items := _parse_lines(native.readInbox())
	if items.is_empty():
		inbox_box.add_child(_label("Inbox is empty.", MUTED))
		return
	items.reverse()
	for item in items.slice(0, 30):
		var when := Time.get_datetime_string_from_unix_time(int(item.get("created_ms", 0)) / 1000, true)
		inbox_box.add_child(_label("• %s" % item.get("text", ""), TEXT))
		inbox_box.add_child(_label("   %s (UTC) via %s" % [when, item.get("source", "?")], MUTED, 15))


func _on_clear_pressed() -> void:
	if native:
		native.clearInbox()
	_refresh_inbox()


func _on_celebrate_pressed() -> void:
	# Preview of the 3-5 s celebration banner a finished task will play.
	banner.visible = true
	banner.modulate.a = 0.0
	var tw := create_tween()
	tw.tween_property(banner, "modulate:a", 1.0, 0.25)
	tw.tween_interval(3.5)
	tw.tween_property(banner, "modulate:a", 0.0, 0.4)
	tw.tween_callback(func(): banner.visible = false)


# ------------------------------------------------------------------ UI building

func _build_ui() -> void:
	var t := Theme.new()
	t.default_font_size = 20
	theme = t

	var bg := ColorRect.new()
	bg.color = BG
	bg.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(bg)

	scroll = ScrollContainer.new()
	scroll.name = "Scroll"
	scroll.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.scroll_deadzone = 8
	add_child(scroll)

	var margin := MarginContainer.new()
	margin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for side in ["left", "right", "top", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 20)
	scroll.add_child(margin)

	var col := VBoxContainer.new()
	col.add_theme_constant_override("separation", 14)
	margin.add_child(col)

	col.add_child(_label("Kwezt", GOLD, 40))
	col.add_child(_label("Spike 1: start-up time and quick capture", MUTED, 17))

	var c1 := _card(col, "Start-up", "How long this screen took to appear. Budget on a 2019 mid-range phone: %d ms." % JOURNAL_BUDGET_MS)
	startup_label = _rich(c1)
	startup_label.text = _muted("Measuring…")
	history_label = _rich(c1)

	var c2 := _card(col, "Quick capture", "Time from tapping the tile, widget or shortcut until you can type. Budget: %d ms." % CAPTURE_BUDGET_MS)
	capture_label = _rich(c2)

	var c3 := _card(col, "Inbox", "Tasks saved by quick capture. Kwezt never opens on its own; check here.")
	inbox_box = VBoxContainer.new()
	inbox_box.mouse_filter = Control.MOUSE_FILTER_PASS
	c3.add_child(inbox_box)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	c3.add_child(row)
	row.add_child(_button("Refresh", "Reload the inbox and capture timings.", _refresh_inbox))
	row.add_child(_button("Clear inbox", "Delete all captured test tasks.", _on_clear_pressed))
	row.add_child(_button("Celebrate", "Preview the banner a finished task will show.", _on_celebrate_pressed))

	var c4 := _card(col, "Your devices", "Your phone and computers on the same Wi-Fi keep each other up to date. Pair once with a code.")
	var devices: VBoxContainer = preload("res://devices_card.gd").new()
	c4.add_child(devices)
	devices.setup(native, self)

	# Touch scrolling: ScrollContainer only sees a finger drag if nothing above it stops the
	# event. Panels and rich text stop events by default, so let them pass through.
	let_touch_through(scroll)

	banner = PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = GOLD
	sb.set_corner_radius_all(14)
	sb.set_content_margin_all(16)
	banner.add_theme_stylebox_override("panel", sb)
	# Full width minus a margin, near the top. (A centred, size-to-content panel let the
	# autowrapping label shrink to one letter per line.)
	banner.anchor_left = 0.0
	banner.anchor_right = 1.0
	banner.offset_left = 24
	banner.offset_right = -24
	banner.offset_top = 30
	banner.visible = false
	banner.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var bl := _label("Quest complete!  +20 Favor", BG, 24)
	bl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	banner.add_child(bl)
	add_child(banner)


static func let_touch_through(root: Node) -> void:
	for child in root.get_children():
		if child is Control and child.mouse_filter == Control.MOUSE_FILTER_STOP:
			child.mouse_filter = Control.MOUSE_FILTER_PASS
		let_touch_through(child)


func _card(parent: Control, title: String, tip: String) -> VBoxContainer:
	var panel := PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = CARD
	sb.set_corner_radius_all(12)
	sb.set_content_margin_all(16)
	panel.add_theme_stylebox_override("panel", sb)
	panel.tooltip_text = tip
	parent.add_child(panel)
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 8)
	panel.add_child(v)
	v.add_child(_label(title, GOLD, 24))
	v.add_child(_label(tip, MUTED, 15))
	return v


func _label(text: String, color: Color, font_size := 20) -> Label:
	var l := Label.new()
	l.text = text
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	l.add_theme_color_override("font_color", color)
	l.add_theme_font_size_override("font_size", font_size)
	return l


func _rich(parent: Control) -> RichTextLabel:
	var r := RichTextLabel.new()
	r.bbcode_enabled = true
	r.fit_content = true
	r.scroll_active = false
	r.add_theme_color_override("default_color", TEXT)
	parent.add_child(r)
	return r


func _button(text: String, tip: String, callback: Callable) -> Button:
	var b := Button.new()
	b.text = text
	b.tooltip_text = tip
	b.custom_minimum_size = Vector2(0, 48)
	b.pressed.connect(callback)
	return b


# ------------------------------------------------------------------ helpers

func _verdict(what: String, ms: int, budget: int) -> String:
	if ms < 0:
		return "%s: not measured" % what
	var ok := ms <= budget
	return "%s in [b][color=#%s]%d ms[/color][/b] %s" % [
		what, (GOOD if ok else BAD).to_html(false), ms, "(within budget)" if ok else "(over the %d ms budget)" % budget]


func _muted(text: String) -> String:
	return "[color=#%s]%s[/color]" % [MUTED.to_html(false), text]


func _fmt(v) -> String:
	return "?" if v == null else str(int(v))


func _median(values: Array[int]) -> int:
	if values.is_empty():
		return 0
	var s := values.duplicate()
	s.sort()
	var mid := s.size() / 2
	if s.size() % 2 == 1:
		return s[mid]
	return (s[mid - 1] + s[mid]) / 2


func _parse_lines(text: String) -> Array:
	var out: Array = []
	for line in text.split("\n", false):
		var v = JSON.parse_string(line)
		if v is Dictionary:
			out.append(v)
	return out


func _read_text(path: String) -> String:
	if not FileAccess.file_exists(path):
		return ""
	return FileAccess.get_file_as_string(path)


func _append_line(path: String, data: Dictionary) -> void:
	var f := FileAccess.open(path, FileAccess.READ_WRITE if FileAccess.file_exists(path) else FileAccess.WRITE)
	if f:
		f.seek_end()
		f.store_line(JSON.stringify(data))
