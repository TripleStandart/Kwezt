extends SceneTree
## Nothing may run off the right edge of a phone screen, even at the largest text size of
## More > App look (0.13.1 bug: tabs, buttons and cards ran off screen at a big text size).
## Opens every tab and overlay at 540 px wide with the biggest text, and fails for any visible
## control that ends right of the screen.
## Run: KWEZT_DATA_DIR=$(mktemp -d) godot --headless --path app -s res://tests/test_big_text.gd

const KTheme := preload("res://ui/kwezt_theme.gd")
const WIDTH := 520   # 20 px narrower than any phone gets, as a safety margin

var failures: Array[String] = []
var _main: Control


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	OS.set_environment("KWEZT_NATIVE_STANDIN", "1")   # include the phone-only cards
	root.size = Vector2i(WIDTH, 960)
	# Once with the look's font, once with Godot's own font (wider), at the biggest text size.
	for with_font in [true, false]:
		var big: ThemePalette = KTheme.DEFAULT_PALETTE.duplicate(true)
		big.font_size = ThemePalette.MAX_FONT_SIZE
		if not with_font:
			big.font = null
		KTheme.set_active(big)
		var main: Control = load("res://main.tscn").instantiate()
		root.add_child(main)
		_main = main
		main.size = Vector2(WIDTH, 960)
		await _frames(3)
		var font_name := "palette font" if with_font else "default font"
		if with_font:
			main.add_field.text = "Dentist @fri @14:00 ^1h #medium !2 ~30m +Home"
			main._on_add()
		for i in main.TABS.size():
			main._show_tab(i)
			await _check(main, "%s tab, %s" % [main.TABS[i], font_name])
		main.cal_mode = "month"
		main._show_tab(1)
		await _check(main, "Calendar month, " + font_name)
		main.cal_mode = "week"
		main._open_editor({}, {"time": "14:30", "day": main.core.today()})
		await _check(main, "task editor, " + font_name)
		for c in main.get_tree().get_nodes_in_group("kwezt_overlay"):
			c.queue_free()
		main._open_guide()
		await _check(main, "guide, " + font_name)
		main.queue_free()
		await _frames(2)
	KTheme.reset_active()
	if failures.is_empty():
		print("Big text test passed.")
		quit(0)
	else:
		for f in failures.slice(0, 25):
			printerr("FAIL: " + f)
		quit(1)


func _frames(n: int) -> void:
	for i in n:
		await process_frame


func _check(main: Control, when: String) -> void:
	await _frames(4)
	_walk(main.get_tree().root, when)


func _walk(node: Node, when: String) -> void:
	for c in node.get_children():
		if c is Control and (c as Control).is_visible_in_tree():
			var ctl := c as Control
			var r := ctl.get_global_rect()
			# Only report the outermost offender (its children overflow with it).
			# Popups added to the window (not the main screen) span the whole window.
			var limit: float = WIDTH if _main.is_ancestor_of(ctl) else ctl.get_viewport_rect().size.x
			if r.end.x > limit + 2 and r.size.x > 0 and not _clipped(ctl):
				failures.append("%s: %s '%s' ends at x=%d (screen %d)" % [when, ctl.get_class(), _name(ctl), r.end.x, limit])
				continue
		_walk(c, when)


## Inside a horizontal scroller (the tab strip) running past the edge is intended.
func _clipped(ctl: Control) -> bool:
	var p := ctl.get_parent()
	while p:
		if p is ScrollContainer and (p as ScrollContainer).horizontal_scroll_mode != ScrollContainer.SCROLL_MODE_DISABLED:
			return true
		p = p.get_parent()
	return false


func _name(ctl: Control) -> String:
	for prop in ["text", "placeholder_text"]:
		if prop in ctl and str(ctl.get(prop)) != "":
			return str(ctl.get(prop)).substr(0, 28)
	return ctl.name
