extends SceneTree
## The top of the app must never collapse (0.9.0 bug: the empty-box hint wrapped one letter per
## line and pushed the tabs off screen). Checks the layout with an empty box, while typing, and
## after adding a task, at phone and desktop sizes.
## Run: KWEZT_DATA_DIR=$(mktemp -d) godot --headless --path app -s res://tests/test_layout.gd

var failures: Array[String] = []


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var main: Control = load("res://main.tscn").instantiate()
	root.add_child(main)
	for size in [Vector2i(540, 960), Vector2i(900, 700)]:
		root.size = size
		main.size = Vector2(size)
		await _frames(3)
		await _check(main, "start, %s" % size)
		main.add_field.text = "Dentist @fri"
		main._on_add_text(main.add_field.text)
		await _check(main, "typing, %s" % size)
		main._on_add()
		await _check(main, "after adding, %s" % size)
		for i in main.TABS.size():
			main._show_tab(i)
			await _check(main, "%s tab, %s" % [main.TABS[i], size])
		main._open_editor({}, {"time": "14:30", "day": main.core.today()})
		await _check(main, "editor, %s" % size)
		for c in main.get_tree().get_nodes_in_group("kwezt_overlay"):
			c.queue_free()
		main._open_view_editor(main._views(), -1)
		await _check(main, "view editor, %s" % size)
		for c in main.get_tree().get_nodes_in_group("kwezt_overlay"):
			c.queue_free()
		main._open_guide()
		await _check(main, "guide, %s" % size)
		for c in main.get_tree().get_nodes_in_group("kwezt_overlay"):
			c.queue_free()
		main._show_tab(0)
	if failures.is_empty():
		print("Layout test passed.")
		quit(0)
	else:
		for f in failures:
			printerr("FAIL: " + f)
		quit(1)


func _frames(n: int) -> void:
	for i in n:
		await process_frame


func _check(main: Control, when: String) -> void:
	await _frames(3)
	var tabs_y: float = main.tab_bar.get_global_rect().position.y
	if tabs_y > 360:
		failures.append("%s: tabs pushed down to y=%d (top area collapsed)" % [when, tabs_y])
	_thin_labels(main, when)


## A label narrower than 40 px with more than one line is the "one letter per line" bug.
func _thin_labels(node: Node, when: String) -> void:
	for c in node.get_children():
		if c is Label and (c as Label).is_visible_in_tree() and not (c as Label).text.is_empty():
			var l := c as Label
			if l.size.x < 40 and l.text.length() > 3 and l.size.y > 60:
				failures.append("%s: label squeezed to %dx%d: '%s'" % [when, l.size.x, l.size.y, l.text.substr(0, 30)])
		_thin_labels(c, when)
