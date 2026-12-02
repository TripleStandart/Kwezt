extends SceneTree
## Regression test: a finger drag must scroll the journal (spike 1 needed the scroll bar).
## Godot's ScrollContainer only sees a drag if no control above it in the tree stops the
## event, so every control inside the scroll area must use mouse_filter PASS or IGNORE.
## Run: godot --headless --path app -s res://tests/test_touch_scroll.gd   (exit 0 = pass)

func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var failures: Array[String] = []
	var main: Control = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	await process_frame

	var scroll: ScrollContainer = main.find_child("Scroll", true, false)
	if scroll == null:
		failures.append("ScrollContainer named 'Scroll' not found")
	else:
		# Add inbox rows the way a refresh does, so rows added later are covered too.
		main._refresh_inbox()
		await process_frame
		_check_filters(scroll, failures)

	if failures.is_empty():
		print("Touch scroll test passed.")
		quit(0)
	else:
		for f in failures:
			printerr("FAIL: " + f)
		quit(1)


func _check_filters(node: Node, failures: Array[String]) -> void:
	for child in node.get_children():
		if child is Control and child.mouse_filter == Control.MOUSE_FILTER_STOP:
			failures.append("%s stops touch drags (mouse_filter STOP)" % child.get_path())
		_check_filters(child, failures)
