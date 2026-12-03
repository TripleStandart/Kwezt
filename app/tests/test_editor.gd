extends SceneTree
## The task editor saves (the old Change task window could not), habits count streaks, and the
## quick-add box explains words and suggests how to finish them.
## Run: KWEZT_DATA_DIR=$(mktemp -d) godot --headless --path app -s res://tests/test_editor.gd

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
	var today := str(main.core.today())
	var tomorrow := Time.get_date_string_from_unix_time(Time.get_unix_time_from_datetime_string(today + "T12:00:00") + 86400)

	# 1. New task with buttons only.
	main._open_editor({}, {})
	await process_frame
	var ed: Control = _editor(main)
	ed.title_field.text = "Water plants"
	ed.title_field.text_changed.emit("Water plants")
	for label in ["Tomorrow", "Set a time", "Every week", "1 h before", "Hard  +", "Urgent"]:
		var b := _button_starting(ed, label)
		if b == null:
			failures.append("editor has no '%s' button" % label)
		else:
			b.pressed.emit()
			await process_frame
	# Hour and minute boxes: typing, and minutes wrapping into the next hour.
	var hour = ed.find_child("Hour", true, false)
	var minute = ed.find_child("Minute", true, false)
	_check(hour != null and minute != null, "no hour/minute boxes")
	if hour != null and minute != null:
		hour.field.text = "17"
		hour.field.text_changed.emit("17")
		minute.field.text = "59"
		minute.field.text_changed.emit("59")
		await process_frame
		_check(ed.s["time"] == "17:59", "typed time is %s" % ed.s["time"])
		minute.step(1)  # 17:59 -> 18:00
		await process_frame
		_check(ed.s["time"] == "18:00", "minute wrap gave %s" % ed.s["time"])
		minute.step(-1)
		minute.step(1)
		hour.field.text = "99"
		hour.field.text_changed.emit("99")
		_check(int(hour.value) == 23, "hour not limited to 23: %s" % hour.value)
		hour.field.text = "18"
		hour.field.text_changed.emit("18")
	# Tags and project.
	var tag_box: LineEdit = null
	for le in ed.find_children("*", "LineEdit", true, false):
		if (le as LineEdit).placeholder_text == "new tag":
			tag_box = le
	_check(tag_box != null, "no tag box")
	if tag_box:
		tag_box.text_submitted.emit("#Garden")
		await process_frame
	ed.s["project"] = "Home"
	_check(ed.typed_line().contains("@tomorrow @18:00 *weekly ^1h #hard !1"), "typed line is '%s'" % ed.typed_line())
	_check(ed.typed_line().ends_with("#garden +Home"), "tags/project missing in '%s'" % ed.typed_line())
	ed.save_button.pressed.emit()
	await process_frame
	var t := _task(main, "Water plants")
	_check(not t.is_empty(), "task not saved from the editor")
	if not t.is_empty():
		_check(t.get("next_day") == tomorrow and t.get("due_time") == "18:00", "day/time wrong: %s %s" % [t.get("next_day"), t.get("due_time")])
		_check(t.get("repeat_word") == "weekly" and t.get("reminders") == [60.0], "repeat/reminder wrong: %s %s" % [t.get("repeat_word"), t.get("reminders")])
		_check(t.get("tags", []) == ["hard", "garden"] and int(t.get("priority", 0)) == 1, "grade/priority/tags wrong: %s %s" % [t.get("tags"), t.get("priority")])
		_check(t.get("project") == "Home", "project wrong: %s" % t.get("project"))

		# 2. Change it: no repeat, no date, normal, easy. Save works.
		main._edit(t)
		await process_frame
		ed = _editor(main)
		for label in ["Never", "No date", "No time", "None", "Normal", "Easy  +"]:
			var b := _button_starting(ed, label)
			if b == null:
				failures.append("editor has no '%s' button" % label)
			else:
				b.pressed.emit()
				await process_frame
		ed.save_button.pressed.emit()
		await process_frame
		t = _task(main, "Water plants")
		_check(t.get("due_day") == null and t.get("repeat_word") == null and t.get("priority") == null, "edit not saved: %s" % str(t))
		_check(t.get("tags", []) == ["easy", "garden"], "grade not changed or tag lost: %s" % str(t.get("tags")))

	# 3. A habit: listed under Habits, streak goes to 1 when done.
	main._open_editor({}, {"habit": true, "repeat": "daily", "day": today, "title": "Meditate", "time": "07:30", "reminder": 0})
	await process_frame
	ed = _editor(main)
	ed.save_button.pressed.emit()
	await process_frame
	main._show_tab(3)
	await process_frame
	_check(_has_text(main.content, "Meditate") and _has_text(main.content, "Streak 0"), "habit not listed with its streak")
	var h := _task(main, "Meditate")
	main._finish(h["id"])
	await process_frame
	main._show_tab(3)
	await process_frame
	_check(_has_text(main.content, "Streak 1"), "streak did not go up")

	# 4. Quick add explains and suggests.
	main.add_field.text = "Dentist @fr"
	main._on_add_text(main.add_field.text)
	await process_frame
	var sug := _button_starting(main.suggest_flow, "@fri")
	_check(sug != null, "no @fri suggestion")
	if sug:
		sug.pressed.emit()
		await process_frame
		_check(main.add_field.text == "Dentist @fri ", "suggestion gave '%s'" % main.add_field.text)
		_check(_has_text(main.chips_flow, "Fri"), "no chip explaining @fri")
	main.add_field.text = "Dentist @blub "
	main._on_add_text(main.add_field.text)
	await process_frame
	_check(_has_text(main.chips_flow, "not understood"), "unknown day not flagged")
	main.add_field.text = "Dentist @24.12 @14:00 #medium"
	var p: Dictionary = main._preset_from_line()
	_check(p.get("title") == "Dentist" and str(p.get("day", "")).ends_with("-12-24") and p.get("time") == "14:00" and p.get("grade") == "medium", "preset wrong: %s" % str(p))

	main._open_guide()
	await process_frame
	if failures.is_empty():
		print("Editor test passed.")
		quit(0)
	else:
		for f in failures:
			printerr("FAIL: " + f)
		quit(1)


func _check(ok: bool, msg: String) -> void:
	if not ok:
		failures.append(msg)


func _editor(main: Node) -> Control:
	for c in main.get_children():
		if c.get_script() == preload("res://ui/task_editor.gd") and not c.is_queued_for_deletion():
			return c
	return null


func _task(main: Node, title: String) -> Dictionary:
	for t in main._tasks():
		if t.get("title") == title:
			return t
	return {}


func _button_starting(node: Node, text: String) -> Button:
	for c in node.get_children():
		if c is Button and (c as Button).text.begins_with(text) and not c.is_queued_for_deletion():
			return c
		var b := _button_starting(c, text)
		if b != null:
			return b
	return null


func _has_text(node: Node, text: String) -> bool:
	for c in node.get_children():
		if c.is_queued_for_deletion():
			continue
		if c is Label and (c as Label).text.contains(text):
			return true
		if _has_text(c, text):
			return true
	return false
