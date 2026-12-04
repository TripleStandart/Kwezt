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
	var hex := '{"banners":[{"text":"Quest complete! Water plants  +20 Favor","kind":"done"}],"favor":120,"debt":5,"playtime_secs":0}'.to_utf8_buffer().hex_encode()
	var s2 := OverlayState.new()
	if not s2.apply_show(hex) or s2.queue.size() != 1 or s2.favor != 120 or s2.debt != 5:
		f.append("apply_show")
	if s2.apply_show("zz"):
		f.append("apply_show accepted garbage")
	var sp := OverlayState.split_banner("Quest complete! Water plants  +20 Favor")
	if sp["headline"] != "QUEST COMPLETE" or sp["title"] != "Water plants" or sp["amount"] != 20 or sp["unit"] != "Favor":
		f.append("split_banner done: %s" % [sp])
	sp = OverlayState.split_banner("Bane! Missed Taxes  +12 Debt")
	if sp["headline"] != "BANE" or sp["title"] != "Missed Taxes" or sp["amount"] != 12:
		f.append("split_banner bane: %s" % [sp])
	sp = OverlayState.split_banner("Missed: Walk (no Debt, untagged)")
	if sp["headline"] != "MISSED" or sp["amount"] != 0:
		f.append("split_banner missed: %s" % [sp])
	if OverlayState.split_banner("Kwezt overlay is on")["title"] != "Kwezt overlay is on":
		f.append("split_banner plain")
	for icon in OverlayIcons.SHAPES:
		var tex := OverlayIcons.texture(icon, 18)
		if tex == null or tex.get_width() != 18:
			f.append("icon %s does not draw" % icon)
	if OverlayIcons.for_kind("bane") != "lock" or OverlayIcons.for_kind("whatever") != "flag":
		f.append("icon for banner kind")
	if f.is_empty():
		print("Overlay state test passed.")
		quit(0)
	else:
		for x in f:
			printerr("FAIL: " + x)
		quit(1)
