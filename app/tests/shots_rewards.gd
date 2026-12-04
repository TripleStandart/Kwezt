extends SceneTree
## Screenshots of the reward screens (not a CI test). Run under a display:
## KWEZT_DATA_DIR=$(mktemp -d) xvfb-run godot --path app -s res://tests/shots_rewards.gd -- /tmp/shots

func _initialize() -> void:
	_run.call_deferred()


func _shot(name: String) -> void:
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
	for line in ["Taxes @today #hard ~2h", "Dishes @today", "Walk @today #easy", "Meditate @today *daily", "Call grandma @tomorrow #medium"]:
		main.add_field.text = line
		main._on_add()
	var tasks: Array = main._tasks()
	main._show_tab(0)
	await _shot("1_today")
	main._finish(tasks[0]["id"])
	await create_timer(0.6).timeout
	await _shot("2_celebration")
	await create_timer(5.0).timeout
	for t in main._tasks().slice(0, 2):
		main._call(main.core.finish(t["id"]))
	main.rewards_call("catch_up")
	main._show_tab(main.SHOP_TAB)
	await _shot("3_shop")
	main.scroll.scroll_vertical = 1400
	await _shot("4_shop_lower")
	var r: Dictionary = main.rewards_call("open")
	main.celebration.chest_moment(r)
	await create_timer(0.8).timeout
	await _shot("5_chest")
	await create_timer(5.0).timeout
	main.celebration.badge_moment("Quester", 1, "Tasks finished")
	await create_timer(0.8).timeout
	await _shot("6_badge")
	await create_timer(4.5).timeout
	main._show_tab(6)
	main.scroll.scroll_vertical = 0
	await _shot("7_progress")
	main.scroll.scroll_vertical = 700
	await _shot("8_progress_lower")
	quit(0)
