extends VBoxContainer
## "Your devices" card: pair this device with your other devices, sync now, pick how often to
## sync on its own, and see sync status. Talks to the Rust core through an object with
## core / coreAsync / coreResult: the KweztNative plugin on Android, core_bridge.gd on a computer.

const KTheme := preload("res://ui/kwezt_theme.gd")
var GOLD: Color = KTheme.GOLD
var TEXT: Color = KTheme.TEXT
var MUTED: Color = KTheme.MUTED

var native: Object = null
var ui: Node = null   # main.gd, for its label/button helpers and colours

var status_label: RichTextLabel
var code_label: Label
var code_edit: LineEdit
var addr_edit: LineEdit
var message_label: Label
var timer: Timer
var last_note_ms := 0.0
var join_running := false
var sync_running := false
var auto_pick: OptionButton
var auto_values: Array[int] = []
var is_phone := OS.get_name() == "Android"


func setup(native_plugin: Object, main_ui: Node) -> void:
	native = native_plugin
	ui = main_ui
	add_theme_constant_override("separation", 10)
	mouse_filter = Control.MOUSE_FILTER_PASS

	status_label = ui._rich(self)

	if native == null:
		status_label.text = ui._muted("Device sync is not available in this build. The kwezt command does the same: kwezt pair, kwezt join <code>, kwezt lan.")
		return

	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	add_child(row)
	row.add_child(ui._button("Sync now", "Look for your devices on this Wi-Fi and sync with them.", _on_sync))
	row.add_child(ui._button("Show code", "Show a code to add another device: it types the code under Join (or runs kwezt join <code>).", _on_pair))

	code_label = ui._label("", GOLD, 34)
	code_label.visible = false
	add_child(code_label)

	add_child(ui._label("To join your other device: tap Show code there (or run kwezt pair on a computer), then type the code here.", MUTED, 15))
	var jrow := HBoxContainer.new()
	jrow.add_theme_constant_override("separation", 10)
	add_child(jrow)
	code_edit = LineEdit.new()
	code_edit.placeholder_text = "42-381-907"
	code_edit.virtual_keyboard_type = LineEdit.KEYBOARD_TYPE_NUMBER
	code_edit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	code_edit.tooltip_text = "The 8-digit code shown by Show code on your other device, or by kwezt pair."
	jrow.add_child(code_edit)
	jrow.add_child(ui._button("Join", "Join the profile of the device showing this code.", _on_join))
	addr_edit = LineEdit.new()
	addr_edit.placeholder_text = "Address, only if not found (e.g. 192.168.1.20:40123)"
	addr_edit.tooltip_text = "kwezt pair also prints an address. Only needed when this device can't find the other one."
	add_child(addr_edit)

	var arow := HBoxContainer.new()
	arow.add_theme_constant_override("separation", 10)
	add_child(arow)
	var alabel: Label = ui._label("Sync on its own:", TEXT, 17)
	alabel.autowrap_mode = TextServer.AUTOWRAP_OFF
	alabel.tooltip_text = "How often this device syncs with your others without you tapping Sync now."
	arow.add_child(alabel)
	auto_pick = OptionButton.new()
	auto_pick.tooltip_text = ("While the app is open, changes go out within seconds. With the app closed, Android syncs at most every 15 minutes, on Wi-Fi." if is_phone
		else "While Kwezt is open, changes go out within seconds and everything is checked at this interval. Off: only when you tap Sync now.")
	# Android runs background jobs at most every 15 minutes, so no 5 minute choice there.
	auto_values.assign([0, 15, 30, 60, 180] if is_phone else [0, 5, 15, 30, 60, 180])
	for m in auto_values:
		auto_pick.add_item(_interval_text(m))
	auto_pick.item_selected.connect(_on_auto_pick)
	arow.add_child(auto_pick)
	if not is_phone:
		add_child(ui._label("To keep syncing while Kwezt is closed: install the kwezt command, then run  kwezt lan install  once.", MUTED, 15))

	message_label = ui._label("", TEXT, 17)
	add_child(message_label)

	timer = Timer.new()
	timer.wait_time = 1.0
	timer.timeout.connect(_poll)
	add_child(timer)
	timer.start()
	_poll()


func _core(cmd: String, arg := {}) -> Dictionary:
	var out = JSON.parse_string(native.core(cmd, JSON.stringify(arg)))
	return out if out is Dictionary else {"ok": false, "error": "no answer"}


func _interval_text(m: int) -> String:
	if m <= 0:
		return "Off"
	if m < 60:
		return "every %d min" % m
	if m == 60:
		return "every hour"
	return "every %d hours" % (m / 60)


func _on_auto_pick(i: int) -> void:
	var m := auto_values[i]
	var r := _core("set_auto_sync", {"minutes": m})
	if not r.get("ok", false):
		message_label.text = "Could not change it: %s" % r.get("error", "?")
		return
	if m > 0:
		# Make sure the service runs now (it may have been off).
		_core("service_start")
		message_label.text = "Syncs on its own %s." % _interval_text(m)
	else:
		_core("service_stop")
		message_label.text = "Automatic sync is off. Tap Sync now when you want to sync."


func _show_auto(minutes: int) -> void:
	var i := auto_values.find(minutes)
	if i < 0:
		# A value set with kwezt lan every N: show it as an extra choice.
		auto_values.append(minutes)
		auto_pick.add_item(_interval_text(minutes))
		i = auto_values.size() - 1
	if auto_pick.selected != i:
		auto_pick.select(i)


func _ago(ms: float) -> String:
	if ms <= 0:
		return "never"
	var s := int(Time.get_unix_time_from_system() - ms / 1000.0)
	if s < 60:
		return "just now"
	if s < 3600:
		return "%d min ago" % (s / 60)
	if s < 86400:
		return "%d h ago" % (s / 3600)
	return "%d days ago" % (s / 86400)


func _poll() -> void:
	if not is_visible_in_tree():
		return
	var s := _core("status")
	if not s.get("ok", false):
		status_label.text = ui._muted("Sync is not available: %s" % s.get("error", "?"))
		return
	var lines: Array[String] = []
	var b: Dictionary = s.get("balance", {})
	lines.append("Profile [b]%s[/b] · this %s: %s" % [s.get("profile", {}).get("name", "?"), "phone" if is_phone else "computer", s.get("device", {}).get("name", "?")])
	if s.get("background", false):
		lines.append(ui._muted("kwezt lan is already syncing this computer in the background."))
	_show_auto(int(s.get("auto_sync_minutes", 15)))
	lines.append(ui._muted("Favor %d · Debt %d · %d open tasks" % [b.get("favor", 0), b.get("debt", 0), s.get("open_tasks", 0)]))
	var devices: Array = s.get("devices", [])
	if devices.is_empty():
		lines.append(ui._muted("No other devices yet. Join one below, or tap Show code."))
	for d in devices:
		lines.append("• %s  [color=#%s]synced %s[/color]" % [d.get("name", "?"), MUTED.to_html(false), _ago(float(d.get("last_sync_ms", 0)))])
	var notes: Array = s.get("notes", [])
	# Something arrived from another device: update the balance and the widgets' schedule.
	for n in notes:
		var at := float(n.get("at_ms", 0))
		if at > last_note_ms:
			if last_note_ms > 0 and int(n.get("received", 0)) > 0:
				for m in ["_update_balance", "_push_schedule"]:
					if ui.has_method(m):
						ui.call_deferred(m)
			last_note_ms = at
	if not notes.is_empty():
		var n: Dictionary = notes[-1]
		var what := ""
		match n.get("kind", ""):
			"synced":
				what = "Last sync: %s, %d in, %d out" % [n.get("device", "?"), n.get("received", 0), n.get("sent", 0)]
			"failed":
				what = "Last problem: %s" % n.get("error", "?")
			"paired", "joined":
				what = "Paired with %s" % n.get("device", "?")
		if what != "":
			lines.append(ui._muted("%s (%s)" % [what, _ago(float(n.get("at_ms", 0)))]))
	status_label.text = "\n".join(lines)

	var p: Dictionary = s.get("pairing", {})
	match p.get("state", "idle"):
		"waiting":
			code_label.visible = true
			code_label.text = p.get("code", "")
			message_label.text = "On the other device, type this code under Your devices → Join (or run:  kwezt join %s)" % p.get("code", "")
		"done":
			code_label.visible = false
			message_label.text = "%s joined your profile." % p.get("device", "A device")
		"failed":
			code_label.visible = false
			message_label.text = "Pairing ended: %s" % p.get("error", "?")
		_:
			code_label.visible = false

	if join_running:
		var r = JSON.parse_string(native.coreResult("join"))
		if r is Dictionary and not r.get("running", false):
			join_running = false
			if r.get("ok", false):
				message_label.text = "Joined %s's profile from %s." % [r.get("profile", "?"), r.get("device", "?")]
				code_edit.text = ""
			else:
				message_label.text = "Could not join: %s" % r.get("error", "?")
	if sync_running:
		var r = JSON.parse_string(native.coreResult("sync_once"))
		if r is Dictionary and not r.get("running", false):
			sync_running = false
			var results: Array = r.get("results", [])
			if not r.get("ok", false):
				message_label.text = "Sync failed: %s" % r.get("error", "?")
			elif results.is_empty():
				message_label.text = "No device found. On your computer run kwezt lan, on the same Wi-Fi."
			else:
				var parts: Array[String] = []
				for x in results:
					if x.has("error"):
						parts.append("%s: not reached" % x.get("device", "?"))
					else:
						parts.append("%s: %d in, %d out" % [x.get("device", "?"), x.get("received", 0), x.get("sent", 0)])
				message_label.text = "Synced. " + ", ".join(parts)


func _on_sync() -> void:
	if sync_running:
		return
	sync_running = true
	message_label.text = "Looking for your devices…"
	native.coreAsync("sync_once", JSON.stringify({"wait_ms": 4000}))


func _on_pair() -> void:
	var r := _core("pair_start")
	if not r.get("ok", false):
		message_label.text = "Could not start pairing: %s" % r.get("error", "?")
	_poll()


func _on_join() -> void:
	if join_running:
		return
	var code := code_edit.text.strip_edges()
	if code.replace("-", "").replace(" ", "").length() != 8:
		message_label.text = "Type all 8 digits of the code."
		return
	join_running = true
	message_label.text = "Looking for the device with that code…"
	native.coreAsync("join", JSON.stringify({"code": code, "addr": addr_edit.text.strip_edges()}))
