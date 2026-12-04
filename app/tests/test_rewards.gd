extends SceneTree
## Rewards end to end: finishing pays buffs and drops a chest, the celebration shows wide (not
## one letter per line), chests open, the shop sells, cosmetics equip, Progress and Shop draw.
## Run: KWEZT_DATA_DIR=$(mktemp -d) godot --headless --path app -s res://tests/test_rewards.gd

var failures: Array[String] = []


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, what: String) -> void:
	if not ok:
		failures.append(what)


func _run() -> void:
	var main: Control = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	if main.core == null:
		printerr("FAIL: core not loaded: " + main.core_error)
		quit(1)
		return
	for line in ["Taxes @today #hard ~2h", "Dishes @today", "Walk @today #easy"]:
		main.add_field.text = line
		main._on_add()
	await process_frame
	var tasks: Array = main._tasks()
	_check(tasks.size() == 3, "expected 3 tasks, got %d" % tasks.size())
	main._show_tab(0)
	await process_frame
	_check(_find_text(main.content, "Bounty +50%"), "no Bounty chip on Today")
	# Finish two in a row: the second gets a Combo.
	var r1: Dictionary = main._call(main.core.finish(tasks[0]["id"]))
	var r2: Dictionary = main._call(main.core.finish(tasks[1]["id"]))
	_check(r1.get("chest") is Dictionary, "no chest for the first finish")
	var combo := false
	for b in r2.get("buffs", []):
		combo = combo or str(b.get("key")).begins_with("combo:")
	_check(combo, "second finish has no combo: %s" % str(r2.get("buffs")))
	main.celebration.finish_moment(r2)
	for i in 4:
		await process_frame
	var panel: Control = main.celebration._panel
	_check(is_instance_valid(panel) and panel.size.x > main.size.x * 0.5, "celebration panel too narrow")
	for l in _labels(panel):
		if l.text.length() > 3 and l.get_line_count() > 3:
			failures.append("celebration label wraps: '%s' on %d lines" % [l.text, l.get_line_count()])
	# Chests open and pay.
	var before := int(main._call(main.core.balance()).get("favor", 0))
	var opened: Dictionary = main.rewards_call("open")
	_check(opened.get("ok", false) and (opened.get("chests", []) as Array).size() >= 2, "open all failed: %s" % str(opened))
	var after := int(main._call(main.core.balance()).get("favor", 0))
	_check(after == before + int(opened.get("favor", 0)) or after > before, "chest Favor not added (%d -> %d)" % [before, after])
	# Own reward saved to the shop, bought, then enjoyed.
	var items: Array = main.rewards_call("shop").get("items", [])
	items.append({"id": "tea", "name": "Cinema tea", "kind": "real", "cost": 20})
	_check(main.rewards_call("save_shop", {"items": items}).get("ok", false), "save_shop failed")
	var bought: Dictionary = main.rewards_call("buy", {"item": "tea"})
	_check(bought.get("ok", false), "buy failed: %s" % str(bought))
	var inv: Array = main.rewards_call("shop").get("inventory", [])
	_check(inv.size() == 1 and inv[0].get("state") == "ready", "inventory wrong: %s" % str(inv))
	if inv.size() == 1:
		_check(main.rewards_call("redeem", {"bought": inv[0]["id"]}).get("ok", false), "redeem failed")
	# Every tab draws, including Shop and Progress.
	for i in main.TABS.size():
		main._show_tab(i)
		await process_frame
		await process_frame
	main._show_tab(main.SHOP_TAB)
	await process_frame
	_check(_find_text(main.content, "Treasury"), "Shop tab has no Treasury")
	_check(_find_text(main.content, "Cinema tea"), "Shop tab misses own reward")
	main._show_tab(6)
	await process_frame
	await process_frame
	_check(_find_text(main.content, "Trophy case"), "Progress tab has no trophy case")
	for l in _labels(main.content):
		if l.text.length() > 4 and l.get_line_count() > l.text.length() / 2:
			failures.append("label one letter per line: '%s'" % l.text)
			break
	if failures.is_empty():
		print("Rewards test passed.")
		quit(0)
	else:
		for f in failures:
			printerr("FAIL: " + f)
		quit(1)


func _labels(node: Node) -> Array:
	var out: Array = []
	if node == null:
		return out
	for child in node.get_children():
		if child is Label:
			out.append(child)
		out.append_array(_labels(child))
	return out


func _find_text(node: Node, text: String) -> bool:
	for l in _labels(node):
		if (l as Label).text.contains(text):
			return true
	return false
