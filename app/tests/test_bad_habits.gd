extends SceneTree
## Breaking bad habits in the app: add one, resist an urge (pays), slip (logs, no Debt), undo,
## the card draws on the Habits tab without squeezed labels, tab icons exist.
## Run: KWEZT_DATA_DIR=$(mktemp -d) godot --headless --path app -s res://tests/test_bad_habits.gd

var failures: Array[String] = []


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, what: String) -> void:
	if not ok:
		failures.append(what)


func _run() -> void:
	var main: Control = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	# A compile error in main.gd leaves a bare Control: fail loudly instead of passing.
	if main.get_script() == null or not main.has_method("bad_call") or main.core == null:
		printerr("FAIL: main.gd did not load or the core is missing")
		quit(1)
		return
	var r: Dictionary = main.bad_call("save", {"title": "Smoking", "mode": "quit", "unit": "times", "period": "day"})
	_check(r.get("ok", false), "save failed: %s" % str(r))
	var list: Array = main.bad_call("list").get("habits", [])
	_check(list.size() == 1, "expected 1 bad habit, got %d" % list.size())
	if list.size() == 1:
		var id := str(list[0]["id"])
		var before := int(main._call(main.core.balance()).get("favor", 0))
		var u: Dictionary = main.bad_call("urge", {"id": id})
		_check(int(u.get("favor", 0)) >= 2, "urge paid %s" % str(u.get("favor")))
		var after := int(main._call(main.core.balance()).get("favor", 0))
		_check(after == before + int(u.get("favor", 0)), "urge Favor not in balance (%d -> %d)" % [before, after])
		var s: Dictionary = main.bad_call("slip", {"id": id, "amount": 1})
		_check(s.get("ok", false) and str(s.get("message", "")) != "", "slip failed: %s" % str(s))
		_check(int(main._call(main.core.balance()).get("debt", 0)) == 0, "a slip cost Debt with Debt off")
		_check(float(main.bad_call("list")["habits"][0]["now_count"]) == 1.0, "slip not counted")
		main.bad_call("undo", {"id": id, "amount": 1})
		_check(float(main.bad_call("list")["habits"][0]["now_count"]) == 0.0, "undo did not take it back")
	main._show_tab(3)
	await process_frame
	await process_frame
	_check(_find(main.content, "Breaking bad habits"), "no bad-habit section on Habits")
	_check(_find(main.content, "Clean for"), "no clean time shown")
	main.bad_editing = {"mode": "reduce"}
	main._refresh()
	await process_frame
	await process_frame
	_check(_find(main.content, "Cut down step by step") or _find_button(main.content, "Save"), "editor did not open")
	main._add_tab_icons()
	_check((main.tab_bar.get_child(3) as Button).icon != null, "tab has no icon")
	for l in _labels(main.content):
		if l.text.length() > 4 and l.get_line_count() > l.text.length() / 2:
			failures.append("label one letter per line: '%s'" % l.text)
			break
	if failures.is_empty():
		print("Bad habits test passed.")
		quit(0)
	else:
		for f in failures:
			printerr("FAIL: " + f)
		quit(1)


func _labels(node: Node) -> Array:
	var out: Array = []
	for child in node.get_children():
		if child is Label:
			out.append(child)
		out.append_array(_labels(child))
	return out


func _find(node: Node, text: String) -> bool:
	for l in _labels(node):
		if (l as Label).text.contains(text):
			return true
	return false


func _find_button(node: Node, text: String) -> bool:
	for child in node.get_children():
		if child is Button and (child as Button).text == text:
			return true
		if _find_button(child, text):
			return true
	return false
