extends SceneTree
## Phone scrolling rules (res://addons/mobile_ui/touch_guard.gd), with touches as Android sends
## them (mouse events from device -1):
## - a vertical drag that starts on a text box or slider scrolls, and neither reacts;
## - a still tap on a text box focuses it (the keyboard opens only then);
## - a sideways drag on a slider moves the slider.
## Run: KWEZT_DATA_DIR=$(mktemp -d) godot --headless --path app -s res://tests/test_touch_guard.gd

var failures: Array[String] = []


func _initialize() -> void:
	_run.call_deferred()


func check(ok: bool, what: String) -> void:
	if not ok:
		failures.append(what)


func _run() -> void:
	OS.set_environment("KWEZT_NATIVE_STANDIN", "1")
	var main: Control = load("res://main.tscn").instantiate()
	root.add_child(main)
	await _frames(3)
	main._show_tab(main.MORE_TAB)   # More: long, with text boxes and sliders
	await _frames(4)
	var scroll: ScrollContainer = main.scroll
	var field := _first_visible(scroll, "LineEdit") as LineEdit
	var slider := _first_visible(scroll, "HSlider") as HSlider
	check(field != null and slider != null, "More tab has a text box and a slider")
	if field and slider:
		# Bring the text box on screen, then drag up from it.
		scroll.scroll_vertical = maxi(0, int(_y_in(scroll, field)) - 200)
		await _frames(2)
		var top := scroll.scroll_vertical
		var p := field.get_global_rect().get_center()
		await _drag(p, p + Vector2(0, -150))
		check(scroll.scroll_vertical > top + 100, "drag on a text box scrolls (%d -> %d)" % [top, scroll.scroll_vertical])
		check(not field.has_focus(), "drag on a text box does not focus it")
		# Vertical drag on a slider: page scrolls, slider stays.
		scroll.scroll_vertical = maxi(0, int(_y_in(scroll, slider)) - 200)
		await _frames(2)
		var before := slider.value
		var sp := slider.get_global_rect().get_center()
		top = scroll.scroll_vertical
		await _drag(sp, sp + Vector2(0, -120))
		check(is_equal_approx(slider.value, before), "vertical drag leaves the slider alone (%s -> %s)" % [before, slider.value])
		check(scroll.scroll_vertical != top, "vertical drag on a slider scrolls")
		# Sideways drag on the slider moves it.
		await _frames(2)
		sp = slider.get_global_rect().get_center()
		before = slider.value
		await _drag(sp, sp + Vector2(120, 0))
		check(slider.value > before, "sideways drag moves the slider (%s -> %s)" % [before, slider.value])
		# Still tap on the text box focuses it.
		scroll.scroll_vertical = maxi(0, int(_y_in(scroll, field)) - 200)
		await _frames(2)
		p = field.get_global_rect().get_center()
		_touch(p, true)
		await _frames(1)
		check(not field.has_focus(), "a text box does not take focus while the finger is still down")
		_touch(p, false)
		await _frames(2)
		check(field.has_focus(), "a still tap focuses the text box")
	if failures.is_empty():
		print("Touch guard test passed.")
		quit(0)
	else:
		for f in failures:
			printerr("FAIL: " + f)
		quit(1)


func _frames(n: int) -> void:
	for i in n:
		await process_frame


func _first_visible(node: Node, cls: String) -> Control:
	for c in node.find_children("*", cls, true, false):
		if (c as Control).is_visible_in_tree():
			return c
	return null


func _y_in(scroll: ScrollContainer, c: Control) -> float:
	return c.get_global_rect().position.y - scroll.get_global_rect().position.y + scroll.scroll_vertical


func _touch(p: Vector2, down: bool) -> void:
	var e := InputEventMouseButton.new()
	e.device = InputEvent.DEVICE_ID_EMULATION
	e.button_index = MOUSE_BUTTON_LEFT
	e.pressed = down
	e.button_mask = MOUSE_BUTTON_MASK_LEFT if down else 0
	e.position = p
	e.global_position = p
	root.push_input(e, true)


func _drag(from: Vector2, to: Vector2) -> void:
	_touch(from, true)
	await _frames(1)
	var steps := 10
	var prev := from
	for i in range(1, steps + 1):
		var p := from.lerp(to, float(i) / steps)
		var m := InputEventMouseMotion.new()
		m.device = InputEvent.DEVICE_ID_EMULATION
		m.button_mask = MOUSE_BUTTON_MASK_LEFT
		m.position = p
		m.global_position = p
		m.relative = p - prev
		prev = p
		root.push_input(m, true)
		await _frames(1)
	_touch(to, false)
	await _frames(2)
