extends SceneTree
## The "Your devices" card with a fake Android plugin: shows status, the pairing code and the
## result of a join. Run: godot --headless --path app -s res://tests/test_devices_card.gd

class FakeNative:
	var pairing := {"state": "idle"}
	var calls: Array[String] = []
	func core(cmd: String, _arg: String) -> String:
		calls.append(cmd)
		if cmd == "pair_start":
			pairing = {"state": "waiting", "code": "42-381-907", "port": 40000}
			return JSON.stringify({"ok": true, "code": "42-381-907"})
		return JSON.stringify({"ok": true, "profile": {"name": "Claudius"}, "device": {"name": "Pixel"},
			"balance": {"favor": 40, "debt": 0}, "open_tasks": 2,
			"devices": [{"name": "mint", "last_sync_ms": Time.get_unix_time_from_system() * 1000.0}],
			"notes": [{"kind": "synced", "device": "mint", "received": 1, "sent": 2, "at_ms": 0}],
			"pairing": pairing})
	func readCaptureTimings() -> String: return ""
	func readInbox() -> String: return ""
	func readStartupLog() -> String: return ""
	func markJournalReady() -> String: return "{}"
	func coreAsync(cmd: String, _arg: String) -> void:
		calls.append("async:" + cmd)
	func coreResult(cmd: String) -> String:
		if cmd == "join":
			return JSON.stringify({"ok": true, "profile": "Claudius", "device": "mint"})
		return ""


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var failures: Array[String] = []
	var main: Control = load("res://main.tscn").instantiate()
	main.native = FakeNative.new()
	root.add_child(main)
	await process_frame
	var card: VBoxContainer = load("res://devices_card.gd").new()
	root.add_child(card)
	card.setup(main.native, main)
	await process_frame
	card._poll()
	var text: String = card.status_label.get_parsed_text()
	for want in ["Claudius", "Pixel", "Favor 40", "mint", "synced just now", "1 in, 2 out"]:
		if not text.contains(want):
			failures.append("status lacks '%s': %s" % [want, text])
	card._on_pair()
	if not card.code_label.visible or card.code_label.text != "42-381-907":
		failures.append("pairing code not shown")
	card.code_edit.text = "12-345-678"
	card._on_join()
	card._poll()
	if not card.message_label.text.contains("Joined Claudius's profile from mint"):
		failures.append("join result not shown: " + card.message_label.text)
	card.code_edit.text = "123"
	card._on_join()
	if not card.message_label.text.contains("8 digits"):
		failures.append("short code accepted")
	# Automatic sync interval: the status value is selected; picking Off stops the service.
	if card.auto_pick.get_item_text(card.auto_pick.selected) != "every 15 min":
		failures.append("interval not shown: " + card.auto_pick.get_item_text(card.auto_pick.selected))
	card._on_auto_pick(0)
	if not ("set_auto_sync" in main.native.calls and "service_stop" in main.native.calls):
		failures.append("Off did not reach the core: %s" % str(main.native.calls))
	# On a computer the app talks to the core itself (same data folder as the kwezt command).
	if main.core != null:
		if main.sync_api == null:
			failures.append("desktop sync bridge missing")
		else:
			var st = JSON.parse_string(main.sync_api.core("status", "{}"))
			if not (st is Dictionary and st.get("ok", false) and st.has("auto_sync_minutes")):
				failures.append("desktop sync status: %s" % str(st))
			var desk: VBoxContainer = load("res://devices_card.gd").new()
			root.add_child(desk)
			desk.setup(main.sync_api, main)
			desk._poll()
			if not desk.status_label.get_parsed_text().contains("this computer"):
				failures.append("desktop card: " + desk.status_label.get_parsed_text())
	if failures.is_empty():
		print("PASS devices card")
		quit(0)
	else:
		for f in failures:
			printerr("FAIL ", f)
		quit(1)
