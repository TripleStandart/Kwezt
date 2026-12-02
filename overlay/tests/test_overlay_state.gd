extends SceneTree
## Overlay logic: feed lines become HUD text and a banner queue.
## Run: godot --headless --path overlay -s res://tests/test_overlay_state.gd   (exit 0 = pass)

func _initialize() -> void:
	var f: Array[String] = []
	var s := OverlayState.new()
	if s.apply_line("not json"):
		f.append("garbage changed the state")
	s.apply_line('{"type":"hud","favor":120,"debt":0,"playtime_secs":0,"game":null}')
	if s.hud_text() != "120 Favor":
		f.append("hud without debt: " + s.hud_text())
	s.apply_line('{"type":"hud","favor":5,"debt":18,"playtime_secs":2700,"game":"x"}')
	if s.hud_text() != "5 Favor  ·  18 Debt  ·  45 min play":
		f.append("hud with debt and playtime: " + s.hud_text())
	s.apply_line('{"type":"banner","kind":"done","text":"Quest complete! Dishes  +10 Favor","in_retroarch":false}')
	s.apply_line('{"type":"banner","kind":"done","text":"shown in RetroArch","in_retroarch":true}')
	if s.queue.size() != 1 or s.queue[0]["kind"] != "done":
		f.append("banner queue: %s" % [s.queue])
	if OverlayState.format_secs(3720) != "1 h 02 min" or OverlayState.format_secs(-61) != "-2 min":
		f.append("format_secs")
	if f.is_empty():
		print("Overlay state test passed.")
		quit(0)
	else:
		for x in f:
			printerr("FAIL: " + x)
		quit(1)
