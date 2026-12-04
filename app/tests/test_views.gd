extends SceneTree
## Custom views on the Tasks tab (filter, sort, group), the tag bar, switching tabs off, and the
## reminders card. Run: KWEZT_DATA_DIR=$(mktemp -d) godot --headless --path app -s res://tests/test_views.gd

var failures: Array[String] = []


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var main: Control = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	if main.core == null:
		printerr("FAIL: core not loaded: " + main.core_error)
		quit(1)
		return
	for line in ["Bike #hard +Home #outside @today", "Read #trivial #calm", "Taxes !1 +Admin @fri", "Walk #outside"]:
		main.core.add(line)

	# Tag bar on "All tasks": tapping #outside shows only those two.
	main._show_tab(2)
	await process_frame
	var tag := _button_starting(main.content, "#outside")
	_check(tag != null, "no #outside tag chip")
	if tag:
		tag.pressed.emit()
		await process_frame
		_check(_has_text(main.content, "Bike") and _has_text(main.content, "Walk") and not _has_text(main.content, "Taxes"), "tag filter wrong")
		main.tag_filter = ""

	# A new view through the editor: project grouping, sorted by name.
	main._open_view_editor(main._views(), -1)
	await process_frame
	var ed: Control = _overlay(main)
	_check(ed != null, "view editor did not open")
	if ed:
		ed.name_field.text = "Projects"
		ed.name_field.text_changed.emit("Projects")
		for label in ["Name", "Project"]:
			var b := _last_button_starting(ed, label)
			if b == null:
				failures.append("view editor has no '%s' button" % label)
			else:
				b.pressed.emit()
				await process_frame
		_check(ed.v.get("sort") == "title" and ed.v.get("group") == "project", "view state: %s" % str(ed.v))
		_check(ed.count_label.text.begins_with("4 tasks"), "count: %s" % ed.count_label.text)
		for b in ed.find_children("*", "Button", true, false):
			if (b as Button).text == "Save":
				(b as Button).pressed.emit()
		await process_frame
	var views: Array = main._views()
	_check(views.size() == 3 and views[2].get("name") == "Projects", "views not saved: %s" % str(views))
	_check(main.view_sel == 2, "new view not selected")
	main._refresh()
	await process_frame
	_check(_has_text(main.content, "Admin") and _has_text(main.content, "No project"), "groups not shown")

	# Switch the Focus tab off; it disappears and stays off after a reload.
	main._set_tab_shown("Focus", false)
	await process_frame
	_check(not (main.tab_bar.get_child(4) as Control).visible, "Focus tab still visible")
	main._load_hidden_tabs()
	_check("Focus" in main.hidden_tabs, "hidden tab not saved")
	main._set_tab_shown("Focus", true)

	# More: reminders card (desktop) and screens card.
	main._show_tab(main.MORE_TAB)
	await process_frame
	_check(_has_text(main.content, "Reminders") and _has_text(main.content, "Screens"), "More is missing the Reminders or Screens card")
	var tick: Dictionary = JSON.parse_string(main.core.remind_tick(false))
	_check(tick.get("ok", false), "remind_tick failed: %s" % str(tick))

	if failures.is_empty():
		print("Views test passed.")
		quit(0)
	else:
		for f in failures:
			printerr("FAIL: " + f)
		quit(1)


func _check(ok: bool, msg: String) -> void:
	if not ok:
		failures.append(msg)


func _overlay(main: Node) -> Control:
	for c in main.get_children():
		if c.get_script() == preload("res://ui/view_editor.gd") and not c.is_queued_for_deletion():
			return c
	return null


func _button_starting(node: Node, text: String) -> Button:
	for c in node.get_children():
		if c is Button and (c as Button).text.begins_with(text) and not c.is_queued_for_deletion():
			return c
		var b := _button_starting(c, text)
		if b != null:
			return b
	return null


## Sort and group sections come last, so the last match is the one in "Sort by"/"Group by".
func _last_button_starting(node: Node, text: String) -> Button:
	var found: Button = null
	for b in node.find_children("*", "Button", true, false):
		if (b as Button).text == text and not b.is_queued_for_deletion():
			found = b
	return found


func _has_text(node: Node, text: String) -> bool:
	for c in node.get_children():
		if c.is_queued_for_deletion():
			continue
		if c is Label and (c as Label).text.contains(text):
			return true
		if c is Button and (c as Button).text.contains(text):
			return true
		if _has_text(c, text):
			return true
	return false
