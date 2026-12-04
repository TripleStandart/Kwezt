extends VBoxContainer
## Habits tab. Layout in habits_screen.tscn; each habit is a res://ui/components/habit_row.tscn.
## The 12-week heatmap and the bad-habits cards are drawn by code into their slots.

const HABIT_ROW := preload("res://ui/components/habit_row.tscn")
const EXAMPLES := [["Meditate", "07:30", 0, "easy"], ["Drink water", "", -1, "trivial"],
	["Walk 30 minutes", "18:00", 0, "medium"], ["Read", "21:00", 10, "easy"]]

var host: Control


func setup(h: Control) -> void:
	host = h
	var today := str(host.core.today())
	%NewHabit.pressed.connect(func(): host._open_editor({}, {"habit": true, "repeat": "daily", "day": today}))
	var habits := []
	for t in host._tasks():
		if t.get("habit", false):
			habits.append(t)
	# Only one of the two cards is needed; drop the other (lighter than hiding it).
	(%List if habits.is_empty() else %Empty).free()
	if habits.is_empty():
		for ex in EXAMPLES:
			var preset := {"habit": true, "repeat": "daily", "day": today, "title": ex[0], "time": ex[1], "reminder": ex[2], "grade": ex[3]}
			var b: Button = host._button(ex[0], "Start a daily \"%s\" habit (you can change everything before saving)." % ex[0], func(): host._open_editor({}, preset))
			%Examples.add_child(b)
	else:
		_fill(habits, today)
	host.in_slot(%BadHabitsSlot, func(): preload("res://screens/bad_habits.gd").new().setup(host))
	%HeatmapSlot.visible = %HeatmapSlot.get_child_count() > 0


func _fill(habits: Array, today: String) -> void:
	var prog: Dictionary = host._call(host.core.progress(84))
	var strips := {}
	if prog.get("ok", false):
		# Habits only here: a 12-week check-in heatmap and a 4-week strip per habit. The overall
		# picture (all tasks, levels, badges) lives on the Progress tab.
		host.in_slot(%HeatmapSlot, host._build_habit_heatmap.bind(prog))
		for hd in prog.get("habits", []):
			strips[str(hd["id"])] = str(hd["days"])
	var column: VBoxContainer = %List.column
	for hb in habits:
		var done: bool = hb.get("done_today", false)
		var per_day := int(hb.get("per_day", 1))
		var bits: Array[String] = []
		if hb.get("repeat_text") != null:
			bits.append(str(hb["repeat_text"]))
		if per_day > 1:
			bits.append("%d times a day" % per_day)
		if hb.get("due_time") != null:
			bits.append("at " + str(hb["due_time"]))
		if not (hb.get("reminders", []) as Array).is_empty():
			bits.append("reminder")
		if hb.get("next_day") != null and str(hb["next_day"]) > today and not done:
			bits.append("next " + host._nice_day(str(hb["next_day"])))
		var row: HBoxContainer = HABIT_ROW.instantiate()
		column.add_child(row)
		row.setup(str(hb.get("title", "")), " · ".join(bits), done, int(hb.get("reps_today", 0)), per_day, int(hb.get("favor", 0)))
		row.finish_pressed.connect(host._finish.bind(hb["id"]))
		row.edit_pressed.connect(host._edit.bind(hb))
		var streak := int(hb.get("streak", 0))
		var best := int(hb.get("best_streak", 0))
		var bonus := int(hb.get("streak_bonus_pct", 0))
		var stext := "Streak %d%s" % [streak, "  (best %d)" % best if best > streak else ""]
		if bonus > 0 and not done:
			stext += "  · today pays +%d %%" % bonus
		elif streak > 0 and streak < 7 and not done:
			stext += "  · bonus from day 8"
		row.set_streak(stext, streak > 0)
		var strip_text: String = strips.get(str(hb["id"]), "")
		if not strip_text.is_empty():
			# The last four weeks, one square per day.
			var strip := Heatmap.new()
			strip.rows = 1
			strip.cell = 9.0
			strip.gap = 2.0
			strip.corner = 2.0
			host._paint_heatmap(strip)
			var vals := []
			for ch in strip_text.right(28):
				vals.append({"d": 1.0, "p": 0.5, "m": 0.0, "o": 0.0, "-": -1.0}[ch])
			strip.values = vals
			strip.tooltip_text = "The last 4 weeks: gold = done, dim = partly, dark = missed, faint = not due."
			row.set_strip(strip)
