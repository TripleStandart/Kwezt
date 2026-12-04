extends SceneTree
## The app talks to the Rust core: add a task, see it on Today, finish it, Favor goes up.
## Run: KWEZT_DATA_DIR=$(mktemp -d) godot --headless --path app -s res://tests/test_tasks.gd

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
	main.add_field.text = "Water plants @today #medium"
	main._on_add()
	await process_frame
	if not _has_text(main.content, "Water plants"):
		failures.append("new task not shown on Today")
	var tasks: Array = main._tasks()
	if tasks.size() != 1:
		failures.append("expected 1 task, got %d" % tasks.size())
	else:
		main._finish(tasks[0]["id"])
		await process_frame
		var b: Dictionary = main._call(main.core.balance())
		# 20 Favor for #medium, +50 % because the only open task is today's Bounty.
		if int(b.get("favor", 0)) != 30:
			failures.append("expected 30 Favor (20 + Bounty), got %s" % b.get("favor"))
		if not main.celebration.is_busy():
			failures.append("no celebration after finishing")
	for i in main.TABS.size():
		main._show_tab(i)
		await process_frame
	main.pomodoro.start_focus()
	main.pomodoro.stop()
	if failures.is_empty():
		print("Tasks test passed.")
		quit(0)
	else:
		for f in failures:
			printerr("FAIL: " + f)
		quit(1)


func _has_text(node: Node, text: String) -> bool:
	for child in node.get_children():
		if child is Label and (child as Label).text.contains(text):
			return true
		if _has_text(child, text):
			return true
	return false
