extends VBoxContainer
## The Today tab: overdue, today (tasks and phone-calendar events in one time line) and
## important. Layout in today_screen.tscn: the three cards are placed there, with their titles
## and hints set in the Inspector. Rows come from res://ui/components (task_row, event_row).
## `host` is main.gd, which gives the core and the row helpers.

@onready var overdue: PanelContainer = %Overdue
@onready var today_card: PanelContainer = %Today
@onready var important: PanelContainer = %Important
@onready var more: Label = %More


func setup(host: Node) -> void:
	if not is_node_ready():
		await ready
	var core: Object = host.core
	var today := str(core.today())
	var by_id := {}
	for t in host._tasks():
		by_id[t["id"]] = t
	# The core decides the order: overdue, due today (by time, then priority), important
	# (priority 1-2 or due tomorrow), soon, later.
	var groups := {"overdue": [], "today": [], "important": []}
	var later := 0
	var f: Dictionary = host._call(core.focus())
	for e in f.get("focus", []):
		var u: String = e.get("urgency", "later")
		if groups.has(u) and by_id.has(e["id"]):
			groups[u].append(by_id[e["id"]])
		else:
			later += 1

	overdue.visible = not groups["overdue"].is_empty()
	for t in groups["overdue"]:
		host._task_row(overdue.column, t)

	var events: Array = host._events_on(host._events(today, 1), today)
	today_card.title_text = "Today, %s" % host._nice_day(today)
	if not events.is_empty():
		today_card.hint_text += " Coloured stripes are events from your phone calendar."
	%Empty.visible = groups["today"].is_empty() and events.is_empty()
	# Events and tasks in one time line: all-day events, untimed tasks, then by time.
	var items := []
	for ev in events:
		items.append({"key": "" if ev.get("all_day", false) else "1" + str(ev.get("time", "")), "event": ev})
	for i in groups["today"].size():
		var t: Dictionary = groups["today"][i]
		items.append({"key": ("1" + str(t["due_time"])) if t.get("due_time") != null else "0", "task": t, "n": i})
	items.sort_custom(func(a, b): return a["key"] < b["key"] or (a["key"] == b["key"] and a.get("n", -1) < b.get("n", -1)))
	for it in items:
		if it.has("event"):
			host._event_row(today_card.column, it["event"], today)
		else:
			host._task_row(today_card.column, it["task"])

	important.visible = not groups["important"].is_empty()
	for t in groups["important"]:
		host._task_row(important.column, t, true)

	more.visible = later > 0
	more.text = more.text.format({"n": later})
