extends SceneTree
## Regression test: the celebration banner must be wide, with its text on one line
## (0.1.1 showed a narrow strip with one letter per line).
## Run: godot --headless --path app -s res://tests/test_banner.gd   (exit 0 = pass)

func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var failures: Array[String] = []
	var main: Control = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main._celebrate("Quest complete!  +20 Favor")
	for i in 3:
		await process_frame
	var banner: Control = main.banner
	var label: Label = banner.get_child(0)
	if banner.size.x < main.size.x * 0.6:
		failures.append("banner is %d px wide on a %d px screen" % [banner.size.x, main.size.x])
	if label.get_line_count() > 1:
		failures.append("banner text wraps onto %d lines" % label.get_line_count())
	if failures.is_empty():
		print("Banner test passed (%d px wide, %d line)." % [banner.size.x, label.get_line_count()])
		quit(0)
	else:
		for f in failures:
			printerr("FAIL: " + f)
		quit(1)
