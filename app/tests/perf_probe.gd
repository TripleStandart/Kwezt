extends SceneTree
## Rough timing of the start screen and core calls (not part of CI).
func _initialize() -> void:
	_run.call_deferred()

func _run() -> void:
	var t0 := Time.get_ticks_usec()
	var main: Control = load("res://main.tscn").instantiate()
	root.add_child(main)
	print("startup ms: ", (Time.get_ticks_usec() - t0) / 1000.0)
	var c = main.core
	for m in ["tasks", "focus", "views", "tags"]:
		var a := Time.get_ticks_usec()
		c.call(m)
		print(m, " ms: ", (Time.get_ticks_usec() - a) / 1000.0)
	var a2 := Time.get_ticks_usec()
	c.schedule(7)
	print("schedule ms: ", (Time.get_ticks_usec() - a2) / 1000.0)
	var a3 := Time.get_ticks_usec()
	main._refresh()
	print("refresh Today ms: ", (Time.get_ticks_usec() - a3) / 1000.0)
	quit(0)
