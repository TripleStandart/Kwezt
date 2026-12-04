extends SceneTree
## Phone-calendar events show next to tasks (Today, Week, Month) and "+" turns one into a task.
## Uses a fake Android helper, so it runs on a desktop.
## Run: KWEZT_DATA_DIR=$(mktemp -d) godot --headless --path app -s res://tests/test_calendar.gd

class FakeNative:
	extends RefCounted
	var today := ""
	var enabled := true
	func calendarStatus() -> String:
		return JSON.stringify({"enabled": enabled, "permission": true,
			"calendars": [{"id": 3, "name": "Work", "account": "me", "color": -16744448, "shown": true}]})
	func readCalendarEvents(_from: String, _days: int) -> String:
		return JSON.stringify([
			{"title": "Team call", "all_day": false, "time": "09:30", "end_time": "10:00", "days": [today],
			 "color": -16744448, "calendar": "Work", "location": "Online"},
			{"title": "Birthday Ana", "all_day": true, "time": "", "days": [today], "color": -65536, "calendar": "Family", "location": ""}])
	func setCalendarEnabled(on: bool) -> void:
		enabled = on
	func setCalendarShown(_id: String, _on: bool) -> void:
		pass
	func readCaptureTimings() -> String:
		return ""
	func readInbox() -> String:
		return ""
	func clearInbox() -> void:
		pass


## On a phone the Java plugin's methods are invisible to has_method(); only has_java_method()
## knows them. Kwezt must still find them (0.9.2 and earlier hid the devices card's Join field).
class FakeJni:
	extends RefCounted
	func has_java_method(m) -> bool:
		return str(m) in ["core", "calendarStatus"]


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var failures: Array[String] = []
	var main: Control = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	if main.core == null:
		printerr("FAIL: core not loaded: " + main.core_error)
		quit(1)
		return
	var fake := FakeNative.new()
	fake.today = str(main.core.today())
	main.native = fake
	for view in [[0, "week"], [1, "week"], [1, "month"]]:
		main.cal_mode = view[1]
		main._show_tab(view[0])
		await process_frame
		var name: String = main.TABS[view[0]] + ("" if view[0] == 0 else " " + view[1])
		if not _has_text(main.content, "Team call"):
			failures.append("event missing on %s" % name)
		if not _has_text(main.content, "Birthday Ana"):
			failures.append("all-day event missing on %s" % name)
	main._show_tab(main.MORE_TAB)
	await process_frame
	if not _has_text(main.content, "Phone calendar"):
		failures.append("no Phone calendar card under More")
	# "+" on the event makes a task with the same day and time.
	main._show_tab(0)
	await process_frame
	var plus := _plus_for(main.content, "Team call")
	if plus == null:
		failures.append("no + button on the event")
	else:
		plus.pressed.emit()
		await process_frame
		var found := false
		for t in main._tasks():
			if t.get("title") == "Team call" and t.get("due_time") == "09:30" and t.get("next_day") == fake.today:
				found = true
		if not found:
			failures.append("+ did not add 'Team call' today at 09:30: %s" % str(main._tasks()))
	# Switched off: no events.
	fake.enabled = false
	main._show_tab(0)
	await process_frame
	if _has_text(main.content, "Team call") and _count_text(main.content, "Team call") > 1:
		failures.append("events still shown after switching off")
	main.native = FakeJni.new()
	if not (main._native_has("core") and main._native_has("calendarStatus")) or main._native_has("nope"):
		failures.append("Java plugin methods not found through has_java_method")
	main.native = null
	if failures.is_empty():
		print("Calendar test passed.")
		quit(0)
	else:
		for f in failures:
			printerr("FAIL: " + f)
		quit(1)


func _has_text(node: Node, text: String) -> bool:
	return _count_text(node, text) > 0


func _count_text(node: Node, text: String) -> int:
	var n := 0
	for child in node.get_children():
		if child is Label and (child as Label).text.contains(text):
			n += 1
		n += _count_text(child, text)
	return n


func _find_button(node: Node, text: String) -> Button:
	for child in node.get_children():
		if child is Button and (child as Button).text == text:
			return child
		var b := _find_button(child, text)
		if b != null:
			return b
	return null


## The "+" button in the same row as the label containing `text`.
func _plus_for(node: Node, text: String) -> Button:
	for child in node.get_children():
		if child is HBoxContainer and _has_text(child, text):
			var b := _find_button(child, "+")
			if b != null:
				return b
		var found := _plus_for(child, text)
		if found != null:
			return found
	return null
