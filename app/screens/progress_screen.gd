extends Node
## The Progress tab: your level, this week's grade, streaks, a year-style heatmap, weekly
## Favor and Debt bars and the trophy case of badges. (Per-habit grids live on the Habits tab.) All numbers come from
## the Rust core (KweztCore.rewards "stats" and "badges"), computed from the ledger.

const KTheme := preload("res://ui/kwezt_theme.gd")
const Charts := preload("res://ui/charts.gd")

var main: Node


func setup(m: Node) -> void:
	main = m
	main.content.add_child(self)
	var summary: Dictionary = main.rewards_call("summary")
	var stats: Dictionary = main.rewards_call("stats", {"weeks": 26})
	var badges: Dictionary = main.rewards_call("badges")
	_level(summary)
	_week(stats)
	_heatmap(stats)
	_bars(stats)
	_badges(badges.get("badges", []))


func _stat(parent: Control, value: String, label: String, color := Color(0, 0, 0, 0)) -> void:
	var v := VBoxContainer.new()
	v.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	v.add_theme_constant_override("separation", 0)
	parent.add_child(v)
	var a: Label = main._label(value, color if color.a > 0 else KTheme.TEXT, 28)
	a.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	a.autowrap_mode = TextServer.AUTOWRAP_OFF
	v.add_child(a)
	var b: Label = main._label(label, KTheme.MUTED, 13)
	b.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	v.add_child(b)


func _level(s: Dictionary) -> void:
	var c: VBoxContainer = main._card("Level %d · %s" % [int(s.get("level", 1)), s.get("level_title", "")], "Every Favor point you ever earned is XP. Each new level drops a chest; levels 5, 10, 15... drop better ones and unlock cosmetics.")
	var r := HBoxContainer.new()
	r.add_theme_constant_override("separation", 14)
	c.add_child(r)
	var badge := Charts.LevelBadge.new()
	badge.custom_minimum_size = Vector2(110, 110)
	var lo := int(s.get("floor", 0))
	var hi := maxi(int(s.get("next", 1)), lo + 1)
	var xp := int(s.get("xp", 0))
	badge.setup(int(s.get("level", 1)), float(xp - lo) / float(hi - lo), s.get("equipped", {}).get("frame"))
	r.add_child(badge)
	var col := VBoxContainer.new()
	col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	col.alignment = BoxContainer.ALIGNMENT_CENTER
	r.add_child(col)
	if s.get("title") != null:
		col.add_child(main._label(str(s["title"]), KTheme.GOLD, 18))
	col.add_child(main._label("%d XP" % xp, KTheme.TEXT, 22))
	var bar := ProgressBar.new()
	bar.show_percentage = false
	bar.max_value = hi - lo
	bar.value = clampi(xp - lo, 0, hi - lo)
	bar.custom_minimum_size = Vector2(0, 14)
	var fill := StyleBoxFlat.new()
	fill.bg_color = KTheme.GOLD
	fill.set_corner_radius_all(7)
	var back := StyleBoxFlat.new()
	back.bg_color = Color(KTheme.TEXT, 0.12)
	back.set_corner_radius_all(7)
	bar.add_theme_stylebox_override("fill", fill)
	bar.add_theme_stylebox_override("background", back)
	col.add_child(bar)
	col.add_child(main._label("%d XP to level %d" % [hi - xp, int(s.get("level", 1)) + 1], KTheme.MUTED, 15))


func _week(st: Dictionary) -> void:
	var w: Dictionary = st.get("week", {})
	var c: VBoxContainer = main._card("This week", "Your week so far. The grade compares tasks done with tasks missed. A clean week (5+ done, nothing missed) drops an epic chest on Monday.")
	var r := HBoxContainer.new()
	c.add_child(r)
	var grade := str(w.get("grade", "-"))
	var gcol: Color = {"S": KTheme.GOLD, "A": KTheme.GOOD, "B": KTheme.GOOD, "C": KTheme.TEXT, "D": KTheme.BAD}.get(grade, KTheme.MUTED)
	_stat(r, grade, "grade", gcol)
	_stat(r, str(int(w.get("done", 0))), "done")
	_stat(r, str(int(w.get("missed", 0))), "missed", KTheme.BAD if int(w.get("missed", 0)) > 0 else Color(0, 0, 0, 0))
	_stat(r, "+%d" % int(w.get("favor", 0)), "Favor", KTheme.GOLD)
	var r2 := HBoxContainer.new()
	c.add_child(r2)
	_stat(r2, str(int(st.get("streak", 0))), "days in a row")
	_stat(r2, str(int(st.get("best_streak", 0))), "best run")
	_stat(r2, str(int(st.get("best_day", 0))), "best day")
	_stat(r2, str(int(st.get("total_done", 0))), "all time")
	_stat(r2, "%dh" % int(int(st.get("focus_minutes", 0)) / 60), "focused")


func _heatmap(st: Dictionary) -> void:
	var c: VBoxContainer = main._card("Last 6 months", "Each square is a day; brighter means more tasks done. Hold the mouse over a square for the number.")
	var h := Charts.DayHeatmap.new()
	h.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.add_child(h)
	h.setup(str(st.get("start", "")), st.get("done", []), KTheme.GOLD)


func _bars(st: Dictionary) -> void:
	var wk: Dictionary = st.get("weeks", {})
	var c: VBoxContainer = main._card("Favor per week", "Gold: Favor earned (tasks, habits and chests). Red: Debt from misses. The last bar is this week.")
	var b := Charts.WeekBars.new()
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.add_child(b)
	b.setup(str(wk.get("start", "")), wk.get("favor", []), wk.get("debt", []))


func _badges(list: Array) -> void:
	var earned := list.filter(func(b): return int(b.get("tier", 0)) > 0).size()
	var c: VBoxContainer = main._card("Trophy case: %d of %d" % [earned, list.size()], "Badges come in bronze, silver and gold. They are yours forever and are never taken.")
	var grid := GridContainer.new()
	grid.columns = 3
	grid.add_theme_constant_override("h_separation", 8)
	grid.add_theme_constant_override("v_separation", 12)
	c.add_child(grid)
	for b in list:
		var v := VBoxContainer.new()
		v.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		v.add_theme_constant_override("separation", 2)
		var tier := int(b.get("tier", 0))
		var nxt = b.get("next")
		v.tooltip_text = "%s: %d%s" % [b.get("desc", ""), int(b.get("value", 0)), (" (next at %d)" % int(nxt)) if nxt != null else " (gold!)"]
		v.mouse_filter = Control.MOUSE_FILTER_PASS
		grid.add_child(v)
		var m := Celebration.Medal.new()
		m.tier = tier
		m.custom_minimum_size = Vector2(0, 70)
		if tier == 0:
			m.modulate = Color(1, 1, 1, 0.5)
		v.add_child(m)
		var n: Label = main._label(str(b.get("name")), KTheme.TEXT if tier > 0 else KTheme.MUTED, 15)
		n.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		n.autowrap_mode = TextServer.AUTOWRAP_OFF   # wrapping labels get no width in a grid
		n.clip_text = true
		v.add_child(n)
		var p: Label = main._label("%d / %d" % [int(b.get("value", 0)), int(nxt)] if nxt != null else "Gold", KTheme.MUTED, 13)
		p.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		p.autowrap_mode = TextServer.AUTOWRAP_OFF
		v.add_child(p)
