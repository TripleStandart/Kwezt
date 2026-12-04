extends Control
## Full-screen task editor: buttons for every option, so nobody has to remember the markers.
## The line at the bottom shows how the same task could be typed, which teaches the markers.
## Opened by main.gd for a new task, a new habit, or to change an existing one.

const T := preload("res://ui/kwezt_theme.gd")
const NumberDial := preload("res://ui/number_dial.gd")
const GRADES := ["trivial", "easy", "medium", "hard", "epic"]
const DAY_KEYS := ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]
const DAY_SHORT := ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
const MONTHS := ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]

signal saved(message: String)
signal closed

var core: Object
var task_id := ""
var today := ""
## The editor's state. day/time "" = none; reminder -1 = none; priority 0 = normal; estimate 0 = none.
var s := {"title": "", "day": "", "time": "", "repeat": "", "reminder": -1, "grade": "", "priority": 0,
	"estimate": 0, "habit": false, "tags": [], "project": "", "per_day": 1}
var time_hint: Label
var picking_date := false
var pick_month := ""   # first day of the month shown in the date picker
var custom_days := false
var confirm_delete := false

var title_field: LineEdit
var body: VBoxContainer
var line_label: Label
var save_button: Button
var error_label: Label


## task: a task dictionary from the core (empty for a new one). preset: fields to start with.
func open(core_obj: Object, task: Dictionary, preset := {}) -> void:
	core = core_obj
	today = str(core.today())
	task_id = str(task.get("id", ""))
	if not task.is_empty():
		s["title"] = str(task.get("title", ""))
		s["day"] = str(task["due_day"]) if task.get("due_day") != null else ""
		s["time"] = str(task["due_time"]) if task.get("due_time") != null else ""
		s["repeat"] = str(task["repeat_word"]) if task.get("repeat_word") != null else ""
		var rem: Array = task.get("reminders", [])
		s["reminder"] = int(rem[0]) if not rem.is_empty() else -1
		s["tags"] = []
		for tag in task.get("tags", []):
			if str(tag) in GRADES:
				s["grade"] = str(tag)
			else:
				s["tags"].append(str(tag))
		s["project"] = str(task["project"]) if task.get("project") != null else ""
		s["priority"] = int(task["priority"]) if task.get("priority") != null else 0
		s["estimate"] = int(task["estimate_minutes"]) if task.get("estimate_minutes") != null else 0
		s["habit"] = bool(task.get("habit", false))
		s["per_day"] = int(task.get("per_day", 1))
	for k in preset:
		s[k] = preset[k]
	if s["habit"] and s["repeat"].is_empty():
		s["repeat"] = "daily"
	custom_days = s["repeat"].contains(",") or (s["repeat"] in DAY_KEYS)
	pick_month = (s["day"] if not s["day"].is_empty() else today).substr(0, 8) + "01"
	_build()


func _build() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_STOP
	var dim := ColorRect.new()
	dim.color = Color(0, 0, 0, 0.55)
	dim.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(dim)

	var frame := MarginContainer.new()
	frame.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side in ["left", "right", "top", "bottom"]:
		frame.add_theme_constant_override("margin_" + side, 10)
	add_child(frame)
	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", T.box(T.BG, 18, T.LINE, 1, 0, 0))
	frame.add_child(panel)
	var outer := VBoxContainer.new()
	outer.add_theme_constant_override("separation", 0)
	panel.add_child(outer)

	# Header with the name.
	var head := MarginContainer.new()
	for side in ["left", "right", "top"]:
		head.add_theme_constant_override("margin_" + side, 16)
	head.add_theme_constant_override("margin_bottom", 8)
	outer.add_child(head)
	var hcol := VBoxContainer.new()
	hcol.add_theme_constant_override("separation", 8)
	head.add_child(hcol)
	var kind := "habit" if s["habit"] else "task"
	hcol.add_child(_label(("New " if task_id.is_empty() else "Change ") + kind, T.GOLD, 24))
	title_field = LineEdit.new()
	title_field.text = s["title"]
	title_field.placeholder_text = "What do you want to do? e.g. Water plants"
	title_field.custom_minimum_size = Vector2(0, 52)
	title_field.text_changed.connect(func(v): s["title"] = v; _update_line())
	hcol.add_child(title_field)

	# Options (scrolls).
	var scroll := ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	outer.add_child(scroll)
	var m := MarginContainer.new()
	m.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for side in ["left", "right"]:
		m.add_theme_constant_override("margin_" + side, 16)
	m.add_theme_constant_override("margin_bottom", 12)
	scroll.add_child(m)
	body = VBoxContainer.new()
	body.add_theme_constant_override("separation", 14)
	m.add_child(body)

	# Footer: the typed form, then Cancel / Save.
	var foot := MarginContainer.new()
	for side in ["left", "right", "bottom"]:
		foot.add_theme_constant_override("margin_" + side, 16)
	foot.add_theme_constant_override("margin_top", 8)
	outer.add_child(foot)
	var fcol := VBoxContainer.new()
	fcol.add_theme_constant_override("separation", 8)
	foot.add_child(fcol)
	line_label = _label("", T.MUTED, 15)
	line_label.tooltip_text = "You could also type this line into the box at the top of the app."
	fcol.add_child(line_label)
	error_label = _label("", T.BAD, 16)
	error_label.visible = false
	fcol.add_child(error_label)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	fcol.add_child(row)
	if not task_id.is_empty():
		var del := _button("Delete", "Delete this %s. Favor and Debt it already earned stay." % kind)
		del.pressed.connect(func():
			if not confirm_delete:
				confirm_delete = true
				del.text = "Tap again to delete"
				return
			core.delete(task_id)
			saved.emit("Deleted: %s" % s["title"])
			_close())
		del.add_theme_color_override("font_color", T.BAD)
		row.add_child(del)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(spacer)
	var cancel := _button("Cancel", "Close without saving.")
	cancel.pressed.connect(_close)
	row.add_child(cancel)
	save_button = _button("Save", "Save this %s." % kind)
	save_button.custom_minimum_size = Vector2(120, 52)
	save_button.add_theme_stylebox_override("normal", T.box(T.GOLD))
	save_button.add_theme_stylebox_override("hover", T.box(T.GOLD.lightened(0.1)))
	save_button.add_theme_color_override("font_color", T.BG)
	save_button.add_theme_color_override("font_hover_color", T.BG)
	save_button.pressed.connect(_save)
	row.add_child(save_button)

	_rebuild()
	if task_id.is_empty():
		title_field.grab_focus.call_deferred()


## Redraws all option sections from the state (the name field stays, so typing is not lost).
func _rebuild() -> void:
	for c in body.get_children():
		c.queue_free()
	_section_when()
	_section_time()
	_section_repeat()
	_section_reminder()
	_section_grade()
	_section_priority()
	_section_estimate()
	_section_tags()
	var habit := CheckBox.new()
	habit.text = "Track as a habit (streak, listed under Habits)"
	habit.button_pressed = s["habit"]
	habit.tooltip_text = "Habits repeat (every day unless you pick something else) and count your streak."
	habit.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	habit.toggled.connect(func(v):
		s["habit"] = v
		if v and s["repeat"].is_empty():
			s["repeat"] = "daily"
		_rebuild())
	body.add_child(habit)
	if s["habit"]:
		_section_per_day()
	_update_line()
	for c in body.get_children():
		_let_touch_through(c)


func _section(title: String, hint: String) -> HFlowContainer:
	var col := VBoxContainer.new()
	col.add_theme_constant_override("separation", 6)
	body.add_child(col)
	var h := HBoxContainer.new()
	col.add_child(h)
	var tl := _label(title, T.TEXT, 18)
	tl.autowrap_mode = TextServer.AUTOWRAP_OFF
	h.add_child(tl)
	if not hint.is_empty():
		var l := _label("  " + hint, T.MUTED, 14)
		l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		h.add_child(l)
	var flow := HFlowContainer.new()
	flow.add_theme_constant_override("h_separation", 8)
	flow.add_theme_constant_override("v_separation", 8)
	col.add_child(flow)
	return flow


func _chip(parent: Control, text: String, on: bool, tip: String, cb: Callable) -> Button:
	var b := _button(text, tip)
	b.toggle_mode = true
	b.button_pressed = on
	b.custom_minimum_size = Vector2(0, 44)
	b.add_theme_font_size_override("font_size", 17)
	b.pressed.connect(func(): cb.call(); _rebuild())
	parent.add_child(b)
	return b


func _section_when() -> void:
	var label := "No date" if s["day"].is_empty() else _nice(s["day"])
	var f := _section("When", label)
	_chip(f, "No date", s["day"].is_empty(), "Someday: no due day.", func(): s["day"] = ""; picking_date = false)
	_chip(f, "Today", s["day"] == today, "Due today.", func(): s["day"] = today; picking_date = false)
	var tom := _add_days(today, 1)
	_chip(f, "Tomorrow", s["day"] == tom, "Due tomorrow.", func(): s["day"] = tom; picking_date = false)
	for i in range(2, 7):
		var d := _add_days(today, i)
		_chip(f, _short(d), s["day"] == d, "Due %s." % _nice(d), func(): s["day"] = d; picking_date = false)
	_chip(f, "Pick a date…", picking_date, "Choose any day on a calendar.", func(): picking_date = not picking_date)
	if picking_date:
		_date_picker()


func _date_picker() -> void:
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 4)
	body.add_child(box)
	var nav := HBoxContainer.new()
	box.add_child(nav)
	var prev := _button("‹", "Previous month.")
	prev.pressed.connect(func(): pick_month = _shift_month(pick_month, -1); _rebuild())
	nav.add_child(prev)
	var p := pick_month.split("-")
	var y := int(p[0])
	var mo := int(p[1])
	var title := _label("%s %d" % [MONTHS[mo - 1], y], T.GOLD, 18)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	nav.add_child(title)
	var nxt := _button("›", "Next month.")
	nxt.pressed.connect(func(): pick_month = _shift_month(pick_month, 1); _rebuild())
	nav.add_child(nxt)
	var grid := GridContainer.new()
	grid.columns = 7
	grid.add_theme_constant_override("h_separation", 4)
	grid.add_theme_constant_override("v_separation", 4)
	box.add_child(grid)
	for n in DAY_SHORT:
		var h := _label(n, T.MUTED, 14)
		h.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		h.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		grid.add_child(h)
	for i in _weekday(pick_month):
		grid.add_child(Control.new())
	var days_in := _days_in_month(y, mo)
	for dn in range(1, days_in + 1):
		var d := "%04d-%02d-%02d" % [y, mo, dn]
		var b := _button(str(dn), _nice(d))
		b.toggle_mode = true
		b.button_pressed = d == s["day"]
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.custom_minimum_size = Vector2(0, 40)
		b.add_theme_font_size_override("font_size", 16)
		if d == today:
			b.add_theme_color_override("font_color", T.GOLD)
		if d < today:
			b.add_theme_color_override("font_color", T.MUTED)
		b.pressed.connect(func(): s["day"] = d; picking_date = false; _rebuild())
		grid.add_child(b)


func _section_time() -> void:
	var f := _section("Time", "")
	time_hint = (f.get_parent().get_child(0) as HBoxContainer).get_child(0) as Label
	_chip(f, "No time", s["time"].is_empty(), "Any time that day.", func(): s["time"] = "")
	_chip(f, "Set a time", not s["time"].is_empty(), "Type the hour and minutes, or drag them up and down.", func():
		if s["time"].is_empty():
			s["time"] = _next_full_hour()
			_need_day())
	_update_time_hint()
	if s["time"].is_empty():
		return
	# Hour and minute boxes: type, drag up/down, scroll, or tap the arrows. Minutes wrap
	# around and move the hour on (59 -> 00 is the next hour).
	var row := HBoxContainer.new()
	row.alignment = BoxContainer.ALIGNMENT_CENTER
	row.add_theme_constant_override("separation", 8)
	body.add_child(row)
	var p: PackedStringArray = s["time"].split(":")
	var hour: VBoxContainer = NumberDial.new()
	hour.min_value = 0
	hour.max_value = 23
	hour.value = int(p[0])
	hour.name = "Hour"
	row.add_child(hour)
	var colon := _label(":", T.TEXT, 34)
	colon.autowrap_mode = TextServer.AUTOWRAP_OFF
	row.add_child(colon)
	var minute: VBoxContainer = NumberDial.new()
	minute.min_value = 0
	minute.max_value = 59
	minute.value = int(p[1])
	minute.name = "Minute"
	row.add_child(minute)
	var apply_time := func():
		s["time"] = "%02d:%02d" % [hour.value, minute.value]
		_update_time_hint()
		_update_line()
	hour.value_changed.connect(func(_v): apply_time.call())
	minute.value_changed.connect(func(_v): apply_time.call())
	minute.wrapped.connect(func(dir): hour.step(dir))
	hour.filled.connect(func():
		minute.field.grab_focus()
		minute.field.select_all())
	# Quick picks for the minutes (the boxes stay the main way).
	var quick := VBoxContainer.new()
	quick.add_theme_constant_override("separation", 4)
	row.add_child(quick)
	for mm in [0, 15, 30, 45]:
		var b := _button(":%02d" % mm, "Set the minutes to %02d." % mm)
		b.custom_minimum_size = Vector2(64, 34)
		b.add_theme_font_size_override("font_size", 15)
		b.pressed.connect(func():
			minute.value = mm
			apply_time.call())
		quick.add_child(b)


func _update_time_hint() -> void:
	if time_hint and is_instance_valid(time_hint):
		var t: String = s["time"]
		time_hint.text = "Time" + ("" if t.is_empty() else "   at " + t)
		if not t.is_empty() and int(t.split(":")[0]) < 4:
			time_hint.text += "  (the night after that day)"


func _next_full_hour() -> String:
	var h: int = Time.get_datetime_dict_from_system()["hour"]
	return "%02d:00" % ((h + 1) % 24)


func _section_tags() -> void:
	var own: Array = s["tags"]
	var f := _section("Tags and project", "for finding and filtering")
	# Tags already in use: tap to add or remove.
	var known: Array = []
	var v = JSON.parse_string(core.tags()) if core.has_method("tags") else null
	if v is Dictionary:
		for pair in v.get("tags", []):
			known.append(str(pair[0]))
	for t in own:
		if not t in known:
			known.append(t)
	for t in known:
		var tag: String = t
		_chip(f, "#" + tag, tag in own, "Tag this task #%s." % tag, func():
			var now: Array = s["tags"]
			if tag in now:
				now.erase(tag)
			else:
				now.append(tag))
	var add := LineEdit.new()
	add.placeholder_text = "new tag"
	add.custom_minimum_size = Vector2(150, 44)
	add.tooltip_text = "Type a tag (one word) and press Enter. Typed in the top box, a tag is #word."
	add.text_submitted.connect(func(t: String):
		var tag: String = t.strip_edges().trim_prefix("#").to_lower().replace(" ", "-")
		if not tag.is_empty() and not tag in GRADES and not tag in s["tags"]:
			s["tags"].append(tag)
		_rebuild())
	f.add_child(add)
	var prow := HBoxContainer.new()
	prow.add_theme_constant_override("separation", 8)
	body.add_child(prow)
	var pl := _label("Project", T.MUTED, 16)
	pl.autowrap_mode = TextServer.AUTOWRAP_OFF
	prow.add_child(pl)
	var proj := LineEdit.new()
	proj.text = s["project"]
	proj.placeholder_text = "none (e.g. Home)"
	proj.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	proj.custom_minimum_size = Vector2(0, 44)
	proj.tooltip_text = "Group tasks by project. Typed in the top box, a project is +Name."
	proj.text_changed.connect(func(t: String): s["project"] = t.strip_edges().trim_prefix("+"); _update_line())
	prow.add_child(proj)
	if v is Dictionary:
		for pair in v.get("projects", []):
			var name: String = str(pair[0])
			if name == s["project"]:
				continue
			var b := _button(name, "Put it in %s." % name)
			b.add_theme_font_size_override("font_size", 15)
			b.custom_minimum_size = Vector2(0, 44)
			b.pressed.connect(func(): s["project"] = name; _rebuild())
			prow.add_child(b)


func _section_repeat() -> void:
	var f := _section("Repeat", _repeat_text())
	var choices := [["Never", ""], ["Every day", "daily"], ["Weekdays", "weekdays"], ["Every week", "weekly"],
		["Every 2 weeks", "2w"], ["Every month", "monthly"]]
	for c in choices:
		var word: String = c[1]
		_chip(f, c[0], s["repeat"] == word and not custom_days, "Repeat: %s." % c[0].to_lower(), func():
			s["repeat"] = word
			custom_days = false
			if not word.is_empty():
				_need_day())
	_chip(f, "Pick days…", custom_days, "Repeat on the weekdays you choose.", func():
		custom_days = not custom_days
		if custom_days and not (s["repeat"].contains(",") or s["repeat"] in DAY_KEYS):
			s["repeat"] = DAY_KEYS[_weekday(s["day"] if not s["day"].is_empty() else today)]
			_need_day())
	if custom_days:
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 4)
		body.add_child(row)
		var chosen: Array = s["repeat"].split(",", false)
		for i in 7:
			var key: String = DAY_KEYS[i]
			var b := _button(DAY_SHORT[i], "Repeat on %s." % key)
			b.toggle_mode = true
			b.button_pressed = key in chosen
			b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			b.add_theme_font_size_override("font_size", 16)
			b.pressed.connect(func():
				var now: Array = s["repeat"].split(",", false)
				if key in now:
					if now.size() > 1:
						now.erase(key)
				else:
					now.append(key)
				var ordered := []
				for k in DAY_KEYS:
					if k in now:
						ordered.append(k)
				s["repeat"] = ",".join(ordered)
				_rebuild())
			row.add_child(b)


func _section_reminder() -> void:
	var hint := "" if s["reminder"] < 0 else ("at %s" % (s["time"] if not s["time"].is_empty() else "9:00") if s["reminder"] == 0 else _minutes(s["reminder"]) + " before")
	var f := _section("Reminder", hint)
	for c in [["None", -1], ["At the time", 0], ["10 min before", 10], ["1 h before", 60], ["1 day before", 1440]]:
		var mins: int = c[1]
		_chip(f, c[0], s["reminder"] == mins, "A phone notification %s." % c[0].to_lower(), func():
			s["reminder"] = mins
			if mins >= 0:
				_need_day())
	if s["reminder"] >= 0 and s["time"].is_empty():
		body.add_child(_label("No time set, so the reminder counts from 9:00 that day.", T.MUTED, 14))


func _section_grade() -> void:
	var f := _section("Difficulty", "how much it pays")
	for g in GRADES:
		var gg: String = g
		var w := _worth(gg)
		_chip(f, "%s  +%d" % [gg.capitalize(), int(w.get("favor", 0))], s["grade"] == gg,
			"%s: +%d Favor when done%s." % [gg.capitalize(), int(w.get("favor", 0)),
			", -%d Debt if missed" % int(w.get("debt", 0)) if int(w.get("debt", 0)) > 0 else ""],
			func(): s["grade"] = "" if s["grade"] == gg else gg)
	if s["grade"].is_empty():
		body.add_child(_label("Not chosen: counts as easy, and a missed task never costs Debt.", T.MUTED, 14))


func _section_priority() -> void:
	var f := _section("Importance", "")
	for c in [["Urgent", 1], ["Important", 2], ["Normal", 0], ["Low", 4]]:
		var p: int = c[1]
		_chip(f, c[0], s["priority"] == p or (p == 0 and s["priority"] == 3), "Urgent and important tasks go to the top and pay a little more.", func(): s["priority"] = p)


func _section_estimate() -> void:
	var f := _section("Takes about", "longer tasks pay more")
	for c in [["?", 0], ["15 min", 15], ["30 min", 30], ["1 h", 60], ["2 h", 120], ["4 h", 240]]:
		var mins: int = c[1]
		_chip(f, c[0], s["estimate"] == mins, "Time estimate." if mins > 0 else "No estimate.", func(): s["estimate"] = mins)


func _section_per_day() -> void:
	var f := _section("Times per day", "each time pays; the day counts once all are done")
	for n in [1, 2, 3, 4, 5, 6, 8, 10]:
		_chip(f, "Once" if n == 1 else "%d×" % n, int(s["per_day"]) == n,
			"Do it once a day." if n == 1 else "Do it %d times a day (like glasses of water). Tap + each time." % n,
			func(): s["per_day"] = n)


## A time, repeat or reminder needs a day; take today when none was chosen.
func _need_day() -> void:
	if s["day"].is_empty():
		s["day"] = today


func _worth(g: String) -> Dictionary:
	var q := {"grade": g}
	if s["estimate"] > 0:
		q["estimate_minutes"] = s["estimate"]
	if s["priority"] > 0:
		q["priority"] = s["priority"]
	var v = JSON.parse_string(core.worth(JSON.stringify(q)))
	return v if v is Dictionary else {}


## The same task as a quick-add line, e.g. "Dentist @fri @14:00 ^1h #medium".
func typed_line() -> String:
	var parts: Array[String] = [s["title"].strip_edges() if not s["title"].strip_edges().is_empty() else "…"]
	if not s["day"].is_empty():
		var rel := _days_between(today, s["day"])
		parts.append("@today" if rel == 0 else ("@tomorrow" if rel == 1 else "@" + _dmy(s["day"])))
	if not s["time"].is_empty():
		parts.append("@" + s["time"])
	if not s["repeat"].is_empty():
		parts.append("*" + s["repeat"])
	if s["reminder"] >= 0:
		parts.append("^" + ("0" if s["reminder"] == 0 else _short_minutes(s["reminder"])))
	if not s["grade"].is_empty():
		parts.append("#" + s["grade"])
	if s["priority"] > 0:
		parts.append("!%d" % s["priority"])
	if s["estimate"] > 0:
		parts.append("~" + _short_minutes(s["estimate"]))
	for t in s["tags"]:
		parts.append("#" + str(t))
	if not s["project"].strip_edges().is_empty():
		parts.append("+" + s["project"].strip_edges().replace(" ", ""))
	return " ".join(parts)


func _update_line() -> void:
	if line_label:
		line_label.text = "Typed, this is:  " + typed_line()


func _save() -> void:
	var title: String = s["title"].strip_edges()
	if title.is_empty():
		error_label.text = "Give it a name first."
		error_label.visible = true
		title_field.grab_focus()
		return
	var f := {
		"title": title,
		"due_day": s["day"] if not s["day"].is_empty() else null,
		"due_time": s["time"] if not s["time"].is_empty() else null,
		"repeat": s["repeat"] if not s["repeat"].is_empty() else null,
		"reminders": [s["reminder"]] if s["reminder"] >= 0 else [],
		"grade": s["grade"] if not s["grade"].is_empty() else null,
		"priority": s["priority"] if s["priority"] > 0 else null,
		"estimate_minutes": s["estimate"] if s["estimate"] > 0 else null,
		"habit": s["habit"],
		"per_day": int(s["per_day"]) if s["habit"] else 1,
		"tags": s["tags"],
		"project": s["project"].strip_edges() if not s["project"].strip_edges().is_empty() else null,
	}
	var r = JSON.parse_string(core.save(task_id, JSON.stringify(f)))
	if not (r is Dictionary and r.get("ok", false)):
		error_label.text = str(r.get("error", "Could not save")) if r is Dictionary else "Could not save"
		error_label.visible = true
		return
	saved.emit(("Saved: " if not task_id.is_empty() else "Added: ") + title)
	_close()


func _close() -> void:
	closed.emit()
	queue_free()


# ------------------------------------------------------------------ small helpers

func _repeat_text() -> String:
	var r: String = s["repeat"]
	if r.is_empty():
		return ""
	match r:
		"daily": return "every day"
		"weekdays": return "Monday to Friday"
		"weekly": return "every week on " + _nice(s["day"] if not s["day"].is_empty() else today).split(" ")[0]
		"2w": return "every 2 weeks"
		"monthly": return "every month"
	return "every " + ", ".join(Array(r.split(",")).map(func(k): return DAY_SHORT[DAY_KEYS.find(k)] if k in DAY_KEYS else k))


func _label(text: String, color: Color, size := 18) -> Label:
	var l := Label.new()
	l.text = text
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	l.add_theme_color_override("font_color", color)
	l.add_theme_font_size_override("font_size", size)
	l.mouse_filter = Control.MOUSE_FILTER_PASS
	return l


func _button(text: String, tip: String) -> Button:
	var b := Button.new()
	b.text = text
	b.tooltip_text = tip
	b.custom_minimum_size = Vector2(0, 48)
	b.mouse_filter = Control.MOUSE_FILTER_PASS
	return b


func _let_touch_through(n: Node) -> void:
	if n is Control and (n as Control).mouse_filter == Control.MOUSE_FILTER_STOP:
		(n as Control).mouse_filter = Control.MOUSE_FILTER_PASS
	for c in n.get_children():
		_let_touch_through(c)


func _unix(d: String) -> int:
	return Time.get_unix_time_from_datetime_string(d + "T12:00:00")


func _add_days(d: String, n: int) -> String:
	return Time.get_date_string_from_unix_time(_unix(d) + n * 86400)


func _days_between(a: String, b: String) -> int:
	return int(round((_unix(b) - _unix(a)) / 86400.0))


func _weekday(d: String) -> int:
	var wd: int = Time.get_datetime_dict_from_unix_time(_unix(d))["weekday"]  # 0 = Sunday
	return (wd + 6) % 7


func _days_in_month(y: int, m: int) -> int:
	var next := "%04d-%02d-01" % [y + (1 if m == 12 else 0), 1 if m == 12 else m + 1]
	return int(Time.get_datetime_dict_from_unix_time(_unix(next) - 86400)["day"])


func _shift_month(first: String, n: int) -> String:
	var p := first.split("-")
	var idx := int(p[0]) * 12 + int(p[1]) - 1 + n
	return "%04d-%02d-01" % [idx / 12, idx % 12 + 1]


func _shift_time(t: String, delta: int) -> String:
	var p := t.split(":")
	var mins := (int(p[0]) * 60 + int(p[1]) + delta + 1440) % 1440
	return "%02d:%02d" % [mins / 60, mins % 60]


func _nice(d: String) -> String:
	var dt := Time.get_datetime_dict_from_unix_time(_unix(d))
	var names := ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
	var rel := _days_between(today, d)
	var base := "%s %d %s" % [names[dt["weekday"]], dt["day"], MONTHS[dt["month"] - 1]]
	if rel == 0:
		return "today, " + base
	if rel == 1:
		return "tomorrow, " + base
	return base


func _short(d: String) -> String:
	var dt := Time.get_datetime_dict_from_unix_time(_unix(d))
	var names := ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
	return "%s %d" % [names[dt["weekday"]], dt["day"]]


## 24.12 (or 24.12.2027 when not this year or the next 12 months).
func _dmy(d: String) -> String:
	var p := d.split("-")
	var within_year := _days_between(today, d) >= 0 and _days_between(today, d) < 330
	return "%d.%d" % [int(p[2]), int(p[1])] + ("" if within_year else ".%s" % p[0])


func _minutes(m: int) -> String:
	if m >= 1440 and m % 1440 == 0:
		return "%d day%s" % [m / 1440, "" if m == 1440 else "s"]
	if m >= 60 and m % 60 == 0:
		return "%d h" % (m / 60)
	return "%d min" % m


func _short_minutes(m: int) -> String:
	if m >= 1440 and m % 1440 == 0:
		return "%dd" % (m / 1440)
	if m >= 60 and m % 60 == 0:
		return "%dh" % (m / 60)
	return "%dm" % m
