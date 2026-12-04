extends SceneTree
## Habits done several times a day count up (1/3, 2/3, 3/3) and the Habits tab shows the
## progress card with its heatmap. Saves a screenshot to the data folder when not headless.
## Run: KWEZT_DATA_DIR=$(mktemp -d) godot --headless --path app -s res://tests/test_habits.gd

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
	var today := str(main.core.today())
	var r: Dictionary = main._call(main.core.save("", JSON.stringify({"title": "Drink water", "due_day": today,
		"repeat": "daily", "habit": true, "per_day": 3, "tags": ["trivial"]})))
	if not r.get("ok", false):
		failures.append("save failed: %s" % r)
	var h: Dictionary = main._tasks()[0]
	if int(h.get("per_day", 0)) != 3:
		failures.append("per_day not saved: %s" % h.get("per_day"))
	main._finish(h["id"])
	await process_frame
	if not main.banner_label.text.contains("1 of 3"):
		failures.append("first rep banner says '%s'" % main.banner_label.text)
	main._finish(h["id"])
	h = main._tasks()[0]
	if int(h.get("reps_today", 0)) != 2 or h.get("done_today", true):
		failures.append("after 2 reps: reps %s done %s" % [h.get("reps_today"), h.get("done_today")])
	main._finish(h["id"])
	h = main._tasks()[0]
	if not h.get("done_today", false):
		failures.append("not done after 3 reps")
	var i: int = main.TABS.find("Habits")
	main._show_tab(i)
	await process_frame
	await process_frame
	if not _find(main.content, "Heatmap"):
		failures.append("no heatmap on the Habits tab")
	if not _find(main.content, "BarChart"):
		failures.append("no bar chart on the Habits tab")
	var p: Dictionary = main._call(main.core.progress(84))
	if int(p.get("week", {}).get("done", 0)) != 3:
		failures.append("week done = %s" % p.get("week"))
	if failures.is_empty():
		print("Habits test passed.")
		quit(0)
	else:
		for f in failures:
			printerr("FAIL: " + f)
		quit(1)


func _find(node: Node, cls: String) -> bool:
	for c in node.get_children():
		var s: Script = c.get_script()
		if s != null and s.get_global_name() == cls:
			return true
		if _find(c, cls):
			return true
	return false
