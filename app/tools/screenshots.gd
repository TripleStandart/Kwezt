extends SceneTree
## Saves a PNG of every tab, to check the look without a phone.
## Needs a real display (not --headless). On a Linux server: 
##   xvfb-run -s "-screen 0 1280x2048x24" godot --path app -s res://tools/screenshots.gd -- out_dir [look [text_size]]
## `look` is optional: a palette file name from res://ui/palettes (for example daylight) or
## "default"; a third argument sets the text size (for example 30). KWEZT_SHOT_WIDTH and
## KWEZT_SHOT_HEIGHT set the window size; KWEZT_SHOT_SAMPLE=1 adds sample tasks.

func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	var out := args[0] if args.size() > 0 else "user://screenshots"
	DirAccess.make_dir_recursive_absolute(out)
	var KTheme = load("res://ui/kwezt_theme.gd")
	if args.size() > 1:
		var p: ThemePalette = (KTheme.DEFAULT_PALETTE if args[1] == "default" else load("res://ui/palettes/%s.tres" % args[1])).duplicate(true)
		if args.size() > 2:
			p.font_size = int(args[2])   # text size, for example 30 to check big text
		KTheme.set_active(p)
	# Tall window so long screens fit in one picture (KWEZT_SHOT_HEIGHT, default 960).
	var h := int(OS.get_environment("KWEZT_SHOT_HEIGHT")) if OS.has_environment("KWEZT_SHOT_HEIGHT") else 960
	# KWEZT_SHOT_WIDTH (default 540, a phone): try 1400 to see a computer window.
	var w := int(OS.get_environment("KWEZT_SHOT_WIDTH")) if OS.has_environment("KWEZT_SHOT_WIDTH") else 540
	DisplayServer.window_set_size(Vector2i(w, h))
	root.size = Vector2i(w, h)
	var main: Control = load("res://main.tscn").instantiate()
	main.ready.connect(func(): OS.low_processor_usage_mode = false; Engine.max_fps = 30)
	root.add_child(main)
	if OS.get_environment("KWEZT_SHOT_SAMPLE") == "1" and main.core:
		# A few sample tasks so lists are not empty (use with an empty KWEZT_DATA_DIR).
		for line in ["Dentist @today @14:00 ^1h #medium", "Water plants @today #easy", "Tax return @tomorrow !1 #hard",
				"Meditate @today *daily #easy", "Read a chapter #trivial"]:
			main.core.add(line)
		main._refresh()
	for i in main.TABS.size():
		main._show_tab(i)
		for f in 4:
			await process_frame
		OS.low_processor_usage_mode = false
		await RenderingServer.frame_post_draw
		var img := root.get_texture().get_image()
		img.save_png(out.path_join("%d_%s.png" % [i, String(main.TABS[i]).to_lower()]))
	if args.size() > 1:
		KTheme.reset_active()
	quit(0)
