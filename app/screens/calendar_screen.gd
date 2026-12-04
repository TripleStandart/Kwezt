extends VBoxContainer
## The Calendar tab: week (a card per day) or month (grid of days and the picked day's card).
## Layout in calendar_screen.tscn; rows and cells are scenes in res://ui/components.
## Which week/month is shown is kept by main.gd (cal_mode, week_shift, month_shift,
## month_selected), so it survives refreshes.

const CARD := preload("res://ui/components/card.tscn")
const AGENDA_ROW := preload("res://ui/components/agenda_row.tscn")
const DAY_CELL := preload("res://ui/components/day_cell.tscn")
const WEEKDAY_NAMES := ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
const MONTH_NAMES := ["January", "February", "March", "April", "May", "June", "July",
	"August", "September", "October", "November", "December"]

var host: Node


func setup(h: Node) -> void:
	host = h
	if not is_node_ready():
		await ready
	%Week.button_pressed = host.cal_mode == "week"
	%Month.button_pressed = host.cal_mode == "month"
	%Week.pressed.connect(func(): host.cal_mode = "week"; host._refresh())
	%Month.pressed.connect(func(): host.cal_mode = "month"; host._refresh())
	%Prev.pressed.connect(func(): _shift(-1))
	%Next.pressed.connect(func(): _shift(1))
	if host.cal_mode == "week":
		_week()
	else:
		_month()


func _shift(n: int) -> void:
	if host.cal_mode == "week":
		host.week_shift += n
	else:
		host.month_shift += n
	host._refresh()


func _card(title: String, tip: String) -> VBoxContainer:
	var c: PanelContainer = CARD.instantiate()
	%Body.add_child(c)
	return c.setup(title, tip)


func _week() -> void:
	var today := str(host.core.today())
	var monday: String = host._monday_of(today, host.week_shift)
	var sunday: String = host._add_days(monday, 6)
	%Prev.tooltip_text = "Previous week."
	%Next.tooltip_text = "Next week."
	%Range.text = "%s – %s" % [host._nice_day(monday), host._nice_day(sunday)]
	%Grid.visible = false
	var entries: Array = host._agenda(monday, sunday)
	var events: Array = host._events(monday, 7)
	for i in 7:
		var d: String = host._add_days(monday, i)
		var c := _card(host._nice_day(d) + ("   today" if d == today else ""), "")
		day_entries(c, entries, d, host._events_on(events, d))


func _month() -> void:
	var today := str(host.core.today())
	var first: String = host._month_first(today, host.month_shift)
	var parts := first.split("-")
	var year := int(parts[0])
	var month := int(parts[1])
	var days_in: int = host._days_in_month(year, month)
	var last := "%04d-%02d-%02d" % [year, month, days_in]
	if host.month_selected.is_empty() or host.month_selected.substr(0, 7) != first.substr(0, 7):
		host.month_selected = today if today.substr(0, 7) == first.substr(0, 7) else first
	%Prev.tooltip_text = "Previous month."
	%Next.tooltip_text = "Next month."
	%Range.text = "%s %d" % [MONTH_NAMES[month - 1], year]
	var entries: Array = host._agenda(first, last)
	var events: Array = host._events(first, days_in)
	var grid: GridContainer = %Grid
	grid.visible = true
	for n in WEEKDAY_NAMES:
		var h := Label.new()
		h.text = n
		h.theme_type_variation = &"HintLabel"
		h.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		h.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		grid.add_child(h)
	for i in host._weekday(first):
		grid.add_child(Control.new())
	for dnum in range(1, days_in + 1):
		var d := "%04d-%02d-%02d" % [year, month, dnum]
		var open := 0
		for e in entries:
			if e["day"] == d and not e["done"]:
				open += 1
		var evs: int = host._events_on(events, d).size()
		var marks := ("•" if open > 0 else "") + ("◦" if evs > 0 else "")
		var tip := "%d open task(s)" % open + (", %d calendar event(s)" % evs if evs > 0 else "")
		var cell: Button = DAY_CELL.instantiate()
		grid.add_child(cell)
		cell.setup(d, dnum, marks, tip, d == today, d == host.month_selected)
		cell.day_picked.connect(func(day): host.month_selected = day; host._refresh())
	var c := _card(host._nice_day(host.month_selected), "• Kwezt task   ◦ phone calendar event")
	day_entries(c, entries, host.month_selected, host._events_on(events, host.month_selected))


## Tasks and phone-calendar events of day `d`: all-day events, untimed tasks, then by time.
func day_entries(parent: Control, entries: Array, d: String, events: Array = []) -> void:
	var items := []
	for e in entries:
		if e["day"] == d:
			items.append({"key": ("1" + str(e["time"])) if e["time"] != null else "0", "task": e})
	for ev in events:
		items.append({"key": "" if ev.get("all_day", false) else "1" + str(ev.get("time", "")), "event": ev})
	items.sort_custom(func(a, b): return a["key"] < b["key"])
	for it in items:
		if it.has("event"):
			host._event_row(parent, it["event"], d)
			continue
		var e: Dictionary = it["task"]
		var row: HBoxContainer = AGENDA_ROW.instantiate()
		parent.add_child(row)
		var time: String = e["time"] if e["time"] != null else ""
		row.setup("✓" if e["done"] else ("!" if e["missed"] else "○"),
			("%s  %s" % [time, e["title"]]).strip_edges() + ("  ↻" if e["repeating"] else ""), e["done"])
		row.finish_pressed.connect(host._finish.bind(e["id"]))
	if items.is_empty():
		var l := Label.new()
		l.text = "Nothing planned."
		l.theme_type_variation = &"HintLabel"
		parent.add_child(l)
