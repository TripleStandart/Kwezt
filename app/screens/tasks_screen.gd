extends VBoxContainer
## The Tasks tab: a bar of views (All tasks, your saved views, + View), the chosen view's
## summary, tag chips, then the tasks in cards. Layout in tasks_screen.tscn; chips are
## res://ui/components/chip.tscn, rows are task_row.tscn. The chosen view and tag are kept by
## main.gd (view_sel, tag_filter), and the view editor still opens from there.

const CARD := preload("res://ui/components/card.tscn")
const CHIP := preload("res://ui/components/chip.tscn")

var host: Node


func setup(h: Node) -> void:
	host = h
	if not is_node_ready():
		await ready
	var views: Array = host._views()
	if host.view_sel >= views.size():
		host.view_sel = -1
	_chip(%Views, "All tasks", host.view_sel == -1, "Every open task, with or without a date.", func(): host.view_sel = -1)
	for i in views.size():
		var idx := i
		_chip(%Views, str(views[i].get("name", "View")), host.view_sel == i, "Your view. Tap again to change it.", func():
			if host.view_sel == idx:
				host._open_view_editor(views, idx)
			else:
				host.view_sel = idx)
	%Views.move_child(%NewView, -1)
	%NewView.pressed.connect(func(): host._open_view_editor(views, -1))

	if host.view_sel >= 0:
		_view(views)
		return
	%Tools.visible = false
	_tags()
	var list: Array = host._tasks()
	var tag: String = host.tag_filter
	if not tag.is_empty():
		list = list.filter(func(t): return tag in t.get("tags", []))
	var dated := []
	var undated := []
	for t in list:
		(dated if t.get("due_day") != null else undated).append(t)
	dated.sort_custom(func(a, b): return str(a.get("next_day", "")) + str(a.get("due_time", "")) < str(b.get("next_day", "")) + str(b.get("due_time", "")))
	if list.is_empty():
		_card("No open tasks", "Add one above, e.g. \"Water plants @tomorrow #easy\"." if tag.is_empty() else "No open task has #%s." % tag)
		return
	if not dated.is_empty():
		var c := _card("With a date", "")
		for t in dated:
			host._task_row(c, t, true)
	if not undated.is_empty():
		var c2 := _card("No date", "Give one a date with ✎ and @fri.")
		for t in undated:
			host._task_row(c2, t)


func _view(views: Array) -> void:
	var v: Dictionary = views[host.view_sel]
	var spec: Dictionary = v.duplicate(true)
	if not host.tag_filter.is_empty():
		spec["tags"] = [host.tag_filter]
	var r: Dictionary = host._call(host.core.view(JSON.stringify(spec)))
	var groups: Array = r.get("groups", [])
	%Summary.text = host._view_summary(v)
	%ChangeView.pressed.connect(host._open_view_editor.bind(views, host.view_sel))
	%Tags.visible = false
	if groups.is_empty():
		_card("Nothing here right now", "No open task matches this view.")
		return
	for g in groups:
		var name := str(g.get("name", ""))
		var c := _card(name if not name.is_empty() else str(v.get("name", "")), "")
		for t in g.get("tasks", []):
			host._task_row(c, t, true)


## Tags in use, as chips: tap one to see only tasks with that tag.
func _tags() -> void:
	var core: Object = host.core
	var r: Dictionary = host._call(core.tags()) if core.has_method("tags") else {}
	var tags: Array = r.get("tags", [])
	%Tags.visible = not tags.is_empty()
	for pair in tags:
		var tag := str(pair[0])
		var b := _chip(%Tags, "#%s  %d" % [tag, int(pair[1])], host.tag_filter == tag,
			"Show only tasks tagged #%s. Tap again for all." % tag,
			func(): host.tag_filter = "" if host.tag_filter == tag else tag)
		b.add_theme_color_override("font_color", preload("res://ui/kwezt_theme.gd").TOKEN_COLORS["tag"].lightened(0.3))


func _chip(parent: Control, text: String, on: bool, tip: String, cb: Callable) -> Button:
	var b: Button = CHIP.instantiate()
	b.text = text
	b.tooltip_text = tip
	b.button_pressed = on
	b.pressed.connect(func():
		cb.call()
		host._refresh())
	parent.add_child(b)
	return b


func _card(title: String, tip: String) -> VBoxContainer:
	var c: PanelContainer = CARD.instantiate()
	%Body.add_child(c)
	return c.setup(title, tip)
