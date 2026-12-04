extends SceneTree
## Pomodoro flows: rounds, short breaks, the long break after the last round, flow_finished,
## and the Focus tab showing the offer to tick off the task. Uses a fake clock.
## Run: KWEZT_DATA_DIR=$(mktemp -d) godot --headless --path app -s res://tests/test_pomodoro.gd

var now := 1_000_000


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var failures: Array[String] = []
	var p := Pomodoro.new()
	root.add_child(p)
	p.clock = func() -> int: return now
	p.apply_settings({"focus": 10, "break": 2, "long_break": 7, "rounds": 2, "auto_breaks": true, "auto_focus": false})
	var flows := []
	p.flow_finished.connect(func(r, m): flows.append([r, m]))
	p.start_focus()
	now += 10 * 60000
	p._on_tick()
	if not (p.running and p.kind() == "break" and p.rounds_done == 1):
		failures.append("after round 1: %s running %s done %d" % [p.kind(), p.running, p.rounds_done])
	now += 2 * 60000
	p._on_tick()
	if p.running:
		failures.append("focus should not start by itself")
	p.start_focus()
	now += 10 * 60000
	p._on_tick()
	if flows != [[2, 20]]:
		failures.append("flow_finished: %s" % [flows])
	if p.kind() != "long_break" or p.seconds_left() != 7 * 60:
		failures.append("long break expected, got %s %d" % [p.kind(), p.seconds_left()])
	now += 7 * 60000
	p._on_tick()
	if p.rounds_done != 0:
		failures.append("flow not reset after long break")
	p.queue_free()

	# The Focus tab after a flow on a task.
	var main: Control = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.add_field.text = "Write report #medium"
	main._on_add()
	var id: String = main._tasks()[0]["id"]
	main.focus_task_id = id
	main._on_flow_finished(4, 100)
	if not main.banner_label.text.contains("Flow complete"):
		failures.append("banner: %s" % main.banner_label.text)
	main._show_tab(main.TABS.find("Focus"))
	await process_frame
	var fs: Node = main.content.get_child(0)
	if not fs.finish_task.visible or not fs.finish_task.text.contains("Write report"):
		failures.append("no offer to finish the task")
	fs.focus_dial.value = 40
	fs._settings_changed()
	fs._save_settings()
	if JSON.parse_string(str(main.core.setting("pomodoro"))).get("focus", 0) != 40.0:
		failures.append("settings not saved: %s" % main.core.setting("pomodoro"))
	fs.finish_task.pressed.emit()
	await process_frame
	if int(main._call(main.core.balance()).get("favor", 0)) <= 0:
		failures.append("finishing from the Focus tab paid nothing")
	if failures.is_empty():
		print("Pomodoro test passed.")
		quit(0)
	else:
		for f in failures:
			printerr("FAIL: " + f)
		quit(1)
