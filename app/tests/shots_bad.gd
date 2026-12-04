extends SceneTree
## Screenshots of the bad-habit cards (not a CI test). See shots_rewards.gd for how to run.

func _initialize() -> void:
	_run.call_deferred()


func _shot(name: String) -> void:
	# The app stops drawing while idle (IdleGovernor): ask for frames first.
	OS.low_processor_usage_mode = false
	for i in 3:
		await process_frame
	await RenderingServer.frame_post_draw
	var dir: String = OS.get_cmdline_user_args()[0] if not OS.get_cmdline_user_args().is_empty() else "/tmp"
	root.get_texture().get_image().save_png("%s/%s.png" % [dir, name])


func _run() -> void:
	root.size = Vector2i(540, 1140)
	var main: Control = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.bad_call("save", {"title": "Smoking", "mode": "quit"})
	main.bad_call("save", {"title": "Doomscrolling", "mode": "reduce", "unit": "minutes", "estimate": 120})
	var list: Array = main.bad_call("list")["habits"]
	main.bad_call("urge", {"id": list[0]["id"]})
	main.bad_call("slip", {"id": list[1]["id"], "amount": 45})
	main._add_tab_icons()
	main._show_tab(3)
	await _shot("b1_habits")
	main.scroll.scroll_vertical = 600
	await _shot("b2_habits_lower")
	main.bad_editing = {"mode": "quit"}
	main._refresh()
	main.scroll.scroll_vertical = 2000
	await _shot("b3_editor")
	quit(0)
