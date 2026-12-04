extends Node
## "Break a bad habit" on the Habits tab: one card per bad habit with its clean time or today's
## limit, what a clean day pays, the streak and next milestone chest, a 4-week strip, and two big
## buttons: "Resisted an urge" (pays now) and "I slipped" (logs honestly; no Debt unless you
## switched it on). Plus the editor to add or change one. Rules: kwezt_core::bad (Rust).

const KTheme := preload("res://ui/kwezt_theme.gd")
const Icons := preload("res://ui/icons/icons.gd")

var main: Node
var editing := {}


func setup(m: Node) -> void:
	main = m
	main.content.add_child(self)
	editing = main.get("bad_editing") if main.get("bad_editing") != null else {}
	var r: Dictionary = main.bad_call("list")
	var list: Array = r.get("habits", [])
	var head := HBoxContainer.new()
	main.content.add_child(head)
	var icon := TextureRect.new()
	icon.texture = Icons.SHIELD
	icon.modulate = KTheme.GOOD
	icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	icon.custom_minimum_size = Vector2(34, 34)
	head.add_child(icon)
	var l: Label = main._label("Breaking bad habits", KTheme.GOLD, 24)
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(l)
	var add: Button = main._button("Break one", "Quit something or cut down on it. Clean days, resisted urges and milestones pay Favor and chests.", func(): _edit({"mode": "quit", "unit": "times", "period": "day"}))
	add.icon = Icons.ADD
	head.add_child(add)
	if list.is_empty() and editing.is_empty():
		var c: VBoxContainer = main._card("Quit or cut down, and get rewarded", "Every clean day pays Favor and drops a chest. Resisting an urge pays right away. 1, 3, 7, 14, 30, 90... days clean drop bigger chests. A slip only costs that day's reward: your best run is kept and half your streak stays.")
		var flow := HFlowContainer.new()
		flow.add_theme_constant_override("h_separation", 8)
		flow.add_theme_constant_override("v_separation", 8)
		c.add_child(flow)
		for ex in [["Smoking", "quit", "times", "day"], ["Doomscrolling", "reduce", "minutes", "day"], ["Sugary drinks", "quit", "times", "day"], ["Late-night snacks", "reduce", "times", "week"]]:
			flow.add_child(main._button(ex[0], "Start from this example (you can change everything before saving).", _edit.bind({"title": ex[0], "mode": ex[1], "unit": ex[2], "period": ex[3]})))
	for h in list:
		_habit_card(h)
	if not editing.is_empty():
		_editor()


func _edit(preset: Dictionary) -> void:
	main.bad_editing = preset
	main._refresh()


func _fmt(x: float) -> String:
	return str(int(round(x))) if absf(x - round(x)) < 0.05 else "%.1f" % x


func _duration(ms: float) -> String:
	var mins := int(ms / 60000.0)
	var d := mins / 1440
	var h := (mins % 1440) / 60
	if d > 0:
		return "%dd %dh" % [d, h]
	return "%dh %dm" % [h, mins % 60]


func _habit_card(h: Dictionary) -> void:
	var quit: bool = h.get("mode") == "quit"
	var unit_word := "min" if h.get("unit") == "minutes" else "times"
	var per := "week" if h.get("period") == "week" else "day"
	var c: VBoxContainer = main._card(str(h.get("title")), ("Quitting: every clean %s pays Favor and drops a chest." % per) if quit else "Cutting down: stay at or under the limit and the %s pays. The limit gets 10 %% lower each week you keep it 80 %% of the time." % per)
	var big := HBoxContainer.new()
	big.add_theme_constant_override("separation", 12)
	c.add_child(big)
	var ic := TextureRect.new()
	ic.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	ic.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	ic.custom_minimum_size = Vector2(46, 46)
	big.add_child(ic)
	var col := VBoxContainer.new()
	col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	col.add_theme_constant_override("separation", 2)
	big.add_child(col)
	if h.get("phase") == "baseline":
		ic.texture = Icons.TIMER
		ic.modulate = KTheme.MUTED
		col.add_child(main._label("Measuring: %d days left" % int(h.get("baseline_left_days", 0)), KTheme.TEXT, 22))
		col.add_child(main._label("Just log honestly for now. Nothing is rewarded or punished yet. Then your first limit is 10 % under your usual amount.", KTheme.MUTED, 14))
	elif quit:
		ic.texture = Icons.LEAF
		ic.modulate = KTheme.GOOD
		col.add_child(main._label("Clean for %s" % _duration(float(h.get("clean_ms", 0))), KTheme.GOOD, 26))
		col.add_child(main._label("A clean %s pays +%d Favor and a chest." % [per, int(h.get("pays", 0))], KTheme.TEXT, 15))
	else:
		var over: bool = h.get("over", false)
		ic.texture = Icons.SHIELD if not over else Icons.URGE
		ic.modulate = KTheme.GOOD if not over else KTheme.BAD
		col.add_child(main._label("%s: %s of %s %s" % ["Today" if per == "day" else "This week", _fmt(float(h.get("now_count", 0))), _fmt(float(h.get("target", 0))), unit_word], KTheme.BAD if over else KTheme.TEXT, 22))
		if over:
			col.add_child(main._label("Over the limit this %s. No reward this time; your streak keeps half and your best run stays." % per, KTheme.MUTED, 14))
		else:
			col.add_child(main._label("%s %s left. Stay under and it pays +%d Favor and a chest." % [_fmt(float(h.get("left", 0))), unit_word, int(h.get("pays", 0))], KTheme.MUTED, 14))
	var stats := HBoxContainer.new()
	c.add_child(stats)
	_stat(stats, "flame", "%d" % int(h.get("streak_days", 0)), "days in a row")
	_stat(stats, "trophy", "%d" % int(h.get("best_days", 0)), "best run")
	_stat(stats, "wave", "%d" % int(h.get("urges_total", 0)), "urges beaten")
	if h.get("next_milestone") != null:
		_stat(stats, "chest", "%d" % int(h["next_milestone"]), "days: next chest")
	_strip(c, h)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	c.add_child(row)
	var left := int(h.get("urge_paid_left", 0))
	var urge: Button = main._button("Resisted an urge" + (" +%d" % int(h.get("urge_favor", 0)) if left > 0 else ""),
		"You felt the urge and didn't. Pays %d Favor, up to 5 times a day (%d left today)." % [int(h.get("urge_favor", 0)), left], _urge.bind(str(h["id"])))
	urge.icon = Icons.URGE
	urge.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(urge)
	var amount := SpinBox.new()
	amount.min_value = 1
	amount.max_value = 600
	amount.value = 1 if h.get("unit") != "minutes" else 15
	amount.step = 1 if h.get("unit") != "minutes" else 5
	amount.suffix = unit_word
	amount.custom_minimum_size = Vector2(120, 48)
	amount.tooltip_text = "How many times or minutes to log."
	if h.get("unit") == "minutes" or not quit:
		row.add_child(amount)
	var slip: Button = main._button("I slipped" if quit else "Log", "Log it honestly. %s" % ("It costs no Debt." if not h.get("punish", false) else "Debt is on for this habit: only being worse than your usual costs Debt."), func(): _slip(str(h["id"]), amount.value))
	slip.icon = Icons.MINUS
	row.add_child(slip)
	var row2 := HBoxContainer.new()
	row2.add_theme_constant_override("separation", 8)
	c.add_child(row2)
	var undo: Button = main._button("Undo last log", "Take back a log you tapped by mistake.", func(): _undo(str(h["id"]), amount.value))
	undo.icon = Icons.UNDO
	row2.add_child(undo)
	var ed: Button = main._button("Change", "Change the name, mode, limit or Debt setting, or delete it.", _edit.bind(h.duplicate()))
	ed.icon = Icons.SETTINGS
	row2.add_child(ed)


func _stat(parent: Control, icon: String, value: String, label: String) -> void:
	var v := VBoxContainer.new()
	v.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	v.add_theme_constant_override("separation", 0)
	parent.add_child(v)
	var top := HBoxContainer.new()
	top.alignment = BoxContainer.ALIGNMENT_CENTER
	v.add_child(top)
	var t := TextureRect.new()
	t.texture = {"flame": Icons.FLAME, "trophy": Icons.TROPHY, "wave": Icons.URGE, "chest": Icons.CHEST}[icon]
	t.modulate = KTheme.GOLD
	t.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	t.custom_minimum_size = Vector2(22, 22)
	t.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	top.add_child(t)
	var a: Label = main._label(value, KTheme.TEXT, 22)
	a.autowrap_mode = TextServer.AUTOWRAP_OFF
	top.add_child(a)
	var b: Label = main._label(label, KTheme.MUTED, 12)
	b.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(b)


## The last 28 days: green = nothing logged, amber = some, red = over the limit.
func _strip(parent: Control, h: Dictionary) -> void:
	var strip := Strip.new()
	strip.days = h.get("days", [])
	strip.before = int(h.get("days_before_start", 0))
	strip.target = float(h.get("target", 0)) if h.get("period") == "day" and h.get("phase") != "baseline" else -1.0
	strip.custom_minimum_size = Vector2(0, 18)
	strip.tooltip_text = "Last 4 weeks, oldest on the left. Green: nothing logged. Amber: within the limit. Red: over it. Grey: before you started."
	parent.add_child(strip)


func _urge(id: String) -> void:
	var r: Dictionary = main.bad_call("urge", {"id": id})
	if not r.get("ok", false):
		main._flash(str(r.get("error", "")), KTheme.BAD)
		return
	if int(r.get("favor", 0)) > 0:
		main.celebration.simple_moment("Urge beaten! +%d Favor" % int(r["favor"]), "That's %d today. Every one you ride out makes the next one weaker." % int(r.get("urges_today", 1)), KTheme.GOOD)
	else:
		main.celebration.simple_moment("Urge beaten!", "Today's paid urges are used up, but it still counts for your badge.", KTheme.GOOD)
	main.check_badges()
	main._refresh()


func _slip(id: String, amount: float) -> void:
	var r: Dictionary = main.bad_call("slip", {"id": id, "amount": amount})
	if not r.get("ok", false):
		main._flash(str(r.get("error", "")), KTheme.BAD)
		return
	main.banner.show_message(str(r.get("message", "Logged.")), 4.5, KTheme.RAISED)
	main._refresh()


func _undo(id: String, amount: float) -> void:
	var r: Dictionary = main.bad_call("undo", {"id": id, "amount": amount})
	main._flash(str(r.get("message", r.get("error", ""))), KTheme.MUTED)
	main._refresh()


func _editor() -> void:
	var e := editing
	var c: VBoxContainer = main._card("Break a bad habit" if str(e.get("id", "")) == "" else "Change: %s" % e.get("title", ""), "Quit: aim for zero from today. Cut down: log for 14 days first, then a limit 10 % under your usual that tightens as you succeed.")
	var name := LineEdit.new()
	name.placeholder_text = "e.g. Smoking, Doomscrolling, Sugary drinks"
	name.text = str(e.get("title", ""))
	name.custom_minimum_size = Vector2(0, 48)
	c.add_child(name)
	var mode := OptionButton.new()
	mode.add_item("Quit (aim for zero)")
	mode.add_item("Cut down step by step")
	mode.selected = 1 if e.get("mode") == "reduce" else 0
	mode.custom_minimum_size = Vector2(0, 48)
	c.add_child(mode)
	var r1 := HBoxContainer.new()
	r1.add_theme_constant_override("separation", 8)
	c.add_child(r1)
	var unit := OptionButton.new()
	unit.add_item("Count times")
	unit.add_item("Count minutes")
	unit.selected = 1 if e.get("unit") == "minutes" else 0
	unit.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	unit.custom_minimum_size = Vector2(0, 48)
	r1.add_child(unit)
	var period := OptionButton.new()
	period.add_item("per day")
	period.add_item("per week")
	period.selected = 1 if e.get("period") == "week" else 0
	period.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	period.custom_minimum_size = Vector2(0, 48)
	r1.add_child(period)
	var r2 := HBoxContainer.new()
	c.add_child(r2)
	var el: Label = main._label("How much now, per day or week (optional, skips the 14 days of measuring)", KTheme.MUTED, 14)
	el.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	r2.add_child(el)
	var est := SpinBox.new()
	est.min_value = 0
	est.max_value = 2000
	est.value = float(e.get("estimate")) if e.get("estimate") != null else 0
	est.custom_minimum_size = Vector2(120, 48)
	r2.add_child(est)
	var r3 := HBoxContainer.new()
	c.add_child(r3)
	var gl: Label = main._label("Goal when cutting down (0 = stop completely)", KTheme.MUTED, 14)
	gl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	r3.add_child(gl)
	var goal := SpinBox.new()
	goal.min_value = 0
	goal.max_value = 2000
	goal.value = float(e.get("goal", 0))
	goal.custom_minimum_size = Vector2(120, 48)
	r3.add_child(goal)
	var grade := OptionButton.new()
	var grades := ["", "easy", "medium", "hard", "epic"]
	for g in ["How hard is it? (easy, no Debt possible)", "Easy", "Medium", "Hard", "Epic"]:
		grade.add_item(g)
	grade.selected = maxi(0, grades.find(str(e.get("grade", "")) if e.get("grade") != null else ""))
	grade.custom_minimum_size = Vector2(0, 48)
	grade.tooltip_text = "Harder habits pay more for each clean day."
	c.add_child(grade)
	var punish := CheckBox.new()
	punish.text = "Debt when I'm worse than my usual (off = honest logging never costs anything)"
	punish.button_pressed = e.get("punish", false)
	punish.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	c.add_child(punish)
	var b := HBoxContainer.new()
	b.add_theme_constant_override("separation", 8)
	c.add_child(b)
	b.add_child(main._button("Save", "Save (syncs to your devices).", func():
		var arg := {"title": name.text.strip_edges(), "mode": "reduce" if mode.selected == 1 else "quit",
			"unit": "minutes" if unit.selected == 1 else "times", "period": "week" if period.selected == 1 else "day",
			"goal": goal.value, "estimate": est.value if est.value > 0 else null, "punish": punish.button_pressed,
			"grade": grades[grade.selected] if grade.selected > 0 else null}
		if str(e.get("id", "")) != "":
			arg["id"] = e["id"]
		var r: Dictionary = main.bad_call("save", arg)
		if not r.get("ok", false):
			main._flash(str(r.get("error", "")), KTheme.BAD)
			return
		main.bad_editing = {}
		main._refresh()))
	if str(e.get("id", "")) != "":
		b.add_child(main._button("Delete", "Remove this habit. Favor already earned stays.", func():
			main.bad_call("delete", {"id": e["id"]})
			main.bad_editing = {}
			main._refresh()))
	b.add_child(main._button("Cancel", "Close without saving.", func():
		main.bad_editing = {}
		main._refresh()))


class Strip extends Control:
	var days: Array = []
	var target := -1.0
	var before := 0   # days at the start of the strip from before the habit existed

	func _draw() -> void:
		var n := days.size()
		if n == 0:
			return
		var w := size.x / n
		for i in n:
			var v := float(days[i])
			var col := Color(KTheme.GOOD, 0.85)
			if i < before:
				col = Color(KTheme.TEXT, 0.08)
			elif v > 0.0:
				col = Color(KTheme.BAD, 0.85) if target >= 0.0 and v > target + 0.001 else Color(KTheme.GOLD, 0.75)
				if target < 0.0:
					col = Color(KTheme.GOLD, 0.75)
			draw_rect(Rect2(i * w + 1, 0, w - 2, size.y), col)
