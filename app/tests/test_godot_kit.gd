extends SceneTree
## Tests for the reusable addons (theme_palette, toast, perf_kit, json_store, widget_bridge) and
## the App look / Widget look cards.
## Run: godot --headless --path app -s res://tests/test_godot_kit.gd   (exit 0 = pass)

const LookCard := preload("res://ui/look_card.gd")
const KTheme := preload("res://ui/kwezt_theme.gd")

var failures: Array[String] = []


func _initialize() -> void:
	_run.call_deferred()


func check(ok: bool, what: String) -> void:
	if not ok:
		failures.append(what)


func _run() -> void:
	_palette()
	_json_store()
	_widget_bridge()
	_widget_look_data()
	await _toast()
	_pomodoro()
	await _cards()
	if failures.is_empty():
		print("Godot kit test passed.")
		quit(0)
	else:
		for f in failures:
			printerr("FAIL: " + f)
		quit(1)


func _palette() -> void:
	var p: ThemePalette = preload("res://ui/kwezt_palette.tres")
	check(p.accent.is_equal_approx(Color("f2b84b")), "default palette accent is Kwezt gold")
	check(KTheme.GOLD.is_equal_approx(p.accent), "KTheme.GOLD comes from the palette")
	check(KTheme.TOKEN_COLORS["repeat"].is_equal_approx(Color("b48cff")), "token colours come from palette extras")
	var t := ThemePaletteBuilder.build(p)
	check(t.get_stylebox("normal", "Button") is StyleBoxFlat, "builder makes button styles")
	check((t.get_stylebox("normal", "LineEdit") as StyleBoxFlat).border_width_left == p.border_width, "border width used")
	var q := p.duplicate(true)
	q.display_name = "Test look"
	q.accent = Color("123456")
	q.border_width = 3
	var path := "user://test_kit/test-look.json"
	check(q.save_json(path) == OK, "palette saves")
	var r := ThemePalette.load_json(path, p)
	check(r != null and r.accent.is_equal_approx(Color("123456")) and r.border_width == 3 and r.display_name == "Test look", "palette loads back")
	check(r != null and r.color("day").is_equal_approx(p.color("day")), "extras survive a round trip")
	check("test-look" in ThemePalette.list_saved("user://test_kit"), "saved palettes are listed")
	check(ThemePalette.file_name(" My Look! ") != "", "file names are safe")
	var bad := ThemePalette.from_dict({"accent": "not a colour", "corner_radius": "x"}, p)
	check(bad.accent.is_equal_approx(p.accent) and bad.corner_radius == p.corner_radius, "bad values keep the base")
	check(LookCard.presets().size() >= 4, "ready-made looks are found (%d)" % LookCard.presets().size())


func _json_store() -> void:
	var path := "user://test_kit/store.json"
	DirAccess.remove_absolute(path)
	var s := JsonStore.new(path, {"volume": 0.8})
	check(s.get_value("volume") == 0.8, "store defaults")
	s.set_value("volume", 0.5)
	check(s.save() == OK, "store saves")
	var other := JsonStore.new(path)
	check(other.get_value("volume") == 0.5, "store reads back")
	check(other.reload_if_changed().is_empty(), "no change, no reload")
	# Another process changes the file (the modified time has a 1 s resolution).
	OS.delay_msec(1100)
	var f := FileAccess.open(path, FileAccess.WRITE)
	f.store_string('{"volume": 0.1, "theme": "ocean"}')
	f.close()
	var keys := s.reload_if_changed()
	check("volume" in keys and "theme" in keys and s.get_value("theme") == "ocean", "external change noticed: %s" % [keys])


func _widget_bridge() -> void:
	var b := WidgetBridge.new("")
	check(b.publish("test", {"n": 1}), "first publish writes")
	check(not b.publish("test", {"n": 1}), "same data is not written again")
	check(b.publish("test", {"n": 2}), "changed data is written")
	check(WidgetBridge.read("test").get("n") == 2.0, "snapshot reads back")
	check(not b.has_native("refreshWidgets"), "no plugin on desktop")


func _widget_look_data() -> void:
	var card := LookCard.new()
	var old := card.load_widget_look('{"border": false, "radius": 8}')
	check(old["border_width"] == 0.0 and old["radius"] == 8.0, "old widget files (border: false) still load")
	var look := card.load_widget_look("")
	look["border_width"] = 3.0
	var back := card.load_widget_look(LookCard.widget_json(look))
	check(back["border_width"] == 3.0, "border width round trip")
	check((back["accent"] as Color).is_equal_approx(look["accent"]), "widget colours round trip")
	card.free()


func _pomodoro() -> void:
	var p := Pomodoro.new()
	root.add_child(p)
	var now := [1_000_000]
	p.clock = func() -> int: return now[0]
	var ended := []
	p.round_ended.connect(func(kind, start, minutes, completed): ended.append([kind, start, minutes, completed]))
	p.start_focus()
	check(p.running and p.seconds_left() == 25 * 60, "focus round starts at 25:00")
	now[0] += 10 * 60000
	check(Pomodoro.clock_text(p.seconds_left()) == "15:00", "15 minutes left after 10")
	p.stop()
	check(ended == [["focus", 1_000_000, 10, false]], "early stop logs 10 minutes: %s" % [ended])
	p.start_break()
	now[0] += 5 * 60000
	p._on_tick()
	check(ended.size() == 2 and ended[1][0] == "break" and ended[1][3], "break completes on time")
	p.queue_free()


func _toast() -> void:
	var host := Control.new()
	host.size = Vector2(540, 900)
	root.add_child(host)
	var t := Toast.new()
	t.fade_in = 0.01
	t.fade_out = 0.01
	host.add_child(t)
	t.show_message("one", 0.05)
	t.show_message("two", 0.05)
	await process_frame
	check(t.visible and t.label.text == "one", "first toast shows")
	var next = await t.shown
	check(str(next) == "two" and t.label.text == "two", "queued toast follows")
	await t.dismissed
	check(not t.visible, "toast hides when done")
	host.queue_free()


func _cards() -> void:
	var main: Control = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	check(main.governor != null and main.governor.state == "active", "idle governor runs")
	# Focus tab is a scene; while a round runs it shows Stop instead of Start.
	main._show_tab(4)
	await process_frame
	var fs: Node = main.content.get_child(0)
	check(fs.scene_file_path == "res://screens/focus_screen.tscn", "Focus tab comes from its scene")
	main.pomodoro.start_focus()
	await process_frame
	fs = main.content.get_child(main.content.get_child_count() - 1)
	check(fs.get_node("%Stop").visible and not fs.get_node("%StartFocus").visible, "running timer shows Stop")
	main.pomodoro.stop()
	main._show_tab(main.MORE_TAB)
	await process_frame
	await process_frame
	# Labels in the look grids must stay on one line (0.10 showed one letter per line).
	var grids := main.find_children("*", "GridContainer", true, false)
	check(not grids.is_empty(), "look card has grids")
	for g in grids:
		for c in g.get_children():
			if c is Label:
				check(c.get_line_count() == 1, "grid label '%s' wraps onto %d lines" % [c.text, c.get_line_count()])
	# Apply another look: the whole app is rebuilt with it.
	var ocean: ThemePalette = load("res://ui/palettes/ocean.tres")
	KTheme.set_active(ocean.duplicate(true))
	main.rebuild_look()
	await process_frame
	check(main.GOLD.is_equal_approx(ocean.accent), "app colours follow the applied look")
	check(main.banner.background.is_equal_approx(ocean.accent), "banner follows the look")
	check(main.get_children().filter(func(n): return n is IdleGovernor).size() == 1, "one governor after rebuild")
	KTheme.reset_active()
	check(not FileAccess.file_exists(KTheme.ACTIVE_FILE), "reset removes the saved look")
	main.queue_free()
	await process_frame
