extends Control
## Full-screen editor for a custom view on the Tasks tab: which tasks to show (tags, projects,
## difficulty, importance, dates, habits, words), how to sort them and how to group them.
## Views are saved as the synced setting "views", so every device gets the same list.

const T := preload("res://ui/kwezt_theme.gd")
const GRADES := ["trivial", "easy", "medium", "hard", "epic"]

signal saved(message: String, index: int)
signal closed

var core: Object
var views: Array = []   # every view (the one being edited is views[index], or new)
var index := -1
var v := {}             # the view being edited
var known_tags: Array = []
var known_projects: Array = []
var body: VBoxContainer
var name_field: LineEdit
var count_label: Label
var confirm_delete := false


## all_views: the current list; at: which one to change (-1 = a new view).
func open(core_obj: Object, all_views: Array, at: int) -> void:
	core = core_obj
	views = all_views.duplicate(true)
	index = at
	v = views[at].duplicate(true) if at >= 0 and at < views.size() else {"name": ""}
	for key in ["tags", "exclude_tags", "projects", "grades", "priorities"]:
		if not v.has(key) or not (v[key] is Array):
			v[key] = []
	v["priorities"] = v["priorities"].map(func(x): return int(x))
	for key in ["when", "habits", "state", "text", "sort", "group"]:
		if not v.has(key) or v[key] == null:
			v[key] = ""
	var r = JSON.parse_string(core.tags())
	if r is Dictionary:
		for pair in r.get("tags", []):
			known_tags.append(str(pair[0]))
		for pair in r.get("projects", []):
			known_projects.append(str(pair[0]))
	for t in v["tags"] + v["exclude_tags"]:
		if not t in known_tags:
			known_tags.append(t)
	for p in v["projects"]:
		if not p in known_projects and p != "":
			known_projects.append(p)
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

	var head := MarginContainer.new()
	for side in ["left", "right", "top"]:
		head.add_theme_constant_override("margin_" + side, 16)
	head.add_theme_constant_override("margin_bottom", 8)
	outer.add_child(head)
	var hcol := VBoxContainer.new()
	hcol.add_theme_constant_override("separation", 8)
	head.add_child(hcol)
	hcol.add_child(_label("New view" if index < 0 else "Change view", T.GOLD, 24))
	name_field = LineEdit.new()
	name_field.text = str(v.get("name", ""))
	name_field.placeholder_text = "Name, e.g. Home this week"
	name_field.custom_minimum_size = Vector2(0, 52)
	name_field.text_changed.connect(func(t): v["name"] = t)
	hcol.add_child(name_field)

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

	var foot := MarginContainer.new()
	for side in ["left", "right", "bottom"]:
		foot.add_theme_constant_override("margin_" + side, 16)
	foot.add_theme_constant_override("margin_top", 8)
	outer.add_child(foot)
	var fcol := VBoxContainer.new()
	fcol.add_theme_constant_override("separation", 8)
	foot.add_child(fcol)
	count_label = _label("", T.MUTED, 15)
	fcol.add_child(count_label)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	fcol.add_child(row)
	if index >= 0:
		var del := _button("Delete", "Remove this view. Tasks stay as they are.")
		del.add_theme_color_override("font_color", T.BAD)
		del.pressed.connect(func():
			if not confirm_delete:
				confirm_delete = true
				del.text = "Tap again to delete"
				return
			views.remove_at(index)
			core.set_setting("views", JSON.stringify(views))
			saved.emit("View removed", -1)
			_close())
		row.add_child(del)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(spacer)
	var cancel := _button("Cancel", "Close without saving.")
	cancel.pressed.connect(_close)
	row.add_child(cancel)
	var save := _button("Save", "Save this view. It syncs to your other devices.")
	save.custom_minimum_size = Vector2(120, 52)
	save.add_theme_stylebox_override("normal", T.box(T.GOLD))
	save.add_theme_stylebox_override("hover", T.box(T.GOLD.lightened(0.1)))
	save.add_theme_color_override("font_color", T.BG)
	save.add_theme_color_override("font_hover_color", T.BG)
	save.pressed.connect(_save)
	row.add_child(save)
	_rebuild()
	if index < 0:
		name_field.grab_focus.call_deferred()


func _rebuild() -> void:
	for c in body.get_children():
		c.queue_free()
	_one_of("Show", "state", [["Open tasks", ""], ["Done", "done"], ["All", "all"]])
	_one_of("When", "when", [["Any time", ""], ["Overdue", "overdue"], ["Today", "today"], ["This week", "week"],
		["With a date", "dated"], ["No date", "nodate"]])
	if known_tags.is_empty():
		_section("Tags", "none yet: add #word to a task")
	else:
		var f := _section("With a tag", "any of these")
		for t in known_tags:
			_toggle(f, "#" + t, "tags", t)
		var f2 := _section("Without a tag", "hide these")
		for t in known_tags:
			_toggle(f2, "#" + t, "exclude_tags", t)
	var fp := _section("Project", "any of these")
	for p in known_projects:
		_toggle(fp, p, "projects", p)
	_toggle(fp, "No project", "projects", "")
	var fg := _section("Difficulty", "")
	for g in GRADES:
		_toggle(fg, g.capitalize(), "grades", g)
	var fi := _section("Importance", "")
	for pair in [["Urgent", 1], ["Important", 2], ["Normal", 3], ["Low", 4]]:
		_toggle(fi, pair[0], "priorities", pair[1])
	_one_of("Habits", "habits", [["With habits", ""], ["Only habits", "only"], ["No habits", "hide"]])
	var words := _section("Name contains", "")
	var text := LineEdit.new()
	text.text = str(v.get("text", ""))
	text.placeholder_text = "words (optional)"
	text.custom_minimum_size = Vector2(240, 44)
	text.text_changed.connect(func(t): v["text"] = t; _update_count())
	words.add_child(text)
	_one_of("Sort by", "sort", [["Most urgent", ""], ["Due date", "due"], ["Importance", "priority"], ["Name", "title"],
		["Newest", "newest"], ["Pays most", "worth"], ["Shortest", "length"]])
	_one_of("Group by", "group", [["No groups", ""], ["Project", "project"], ["Tag", "tag"], ["Day", "day"],
		["Importance", "priority"], ["Difficulty", "grade"], ["Urgency", "urgency"]])
	_update_count()


func _update_count() -> void:
	var r = JSON.parse_string(core.view(JSON.stringify(v)))
	if r is Dictionary and r.get("ok", false):
		var n := int(r.get("count", 0))
		count_label.text = "%d task%s match right now." % [n, "" if n == 1 else "s"]
	else:
		count_label.text = ""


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


func _one_of(title: String, key: String, choices: Array) -> void:
	var f := _section(title, "")
	for c in choices:
		var val: String = c[1]
		var b := _chip(f, c[0], str(v.get(key, "")) == val)
		b.pressed.connect(func(): v[key] = val; _rebuild())


func _toggle(parent: Control, text: String, key: String, val) -> void:
	var list: Array = v[key]
	var b := _chip(parent, text, val in list)
	b.pressed.connect(func():
		var now: Array = v[key]
		if val in now:
			now.erase(val)
		else:
			now.append(val)
		_rebuild())


func _chip(parent: Control, text: String, on: bool) -> Button:
	var b := _button(text, "")
	b.toggle_mode = true
	b.button_pressed = on
	b.custom_minimum_size = Vector2(0, 44)
	b.add_theme_font_size_override("font_size", 17)
	parent.add_child(b)
	return b


func _save() -> void:
	if str(v.get("name", "")).strip_edges().is_empty():
		v["name"] = "My view"
	v["name"] = str(v["name"]).strip_edges()
	# Leave out empty choices so the saved setting stays small.
	var clean := {}
	for k in v:
		var val = v[k]
		if (val is Array and val.is_empty()) or (val is String and val.is_empty() and k != "name"):
			continue
		clean[k] = val
	var at := index
	if at >= 0:
		views[at] = clean
	else:
		views.append(clean)
		at = views.size() - 1
	core.set_setting("views", JSON.stringify(views))
	saved.emit("View saved: %s" % clean["name"], at)
	_close()


func _close() -> void:
	closed.emit()
	queue_free()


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
