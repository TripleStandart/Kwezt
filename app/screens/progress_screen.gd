extends VBoxContainer
## The Progress tab: your level, this week's grade, streaks, a year-style heatmap, weekly
## Favor and Debt bars and the trophy case of badges. (Per-habit grids live on the Habits tab.)
## Layout in progress_screen.tscn (numbers: res://ui/components/stat.tscn, badges:
## badge_tile.tscn). All numbers come from the Rust core (KweztCore.rewards "stats" and
## "badges"), computed from the ledger. Charts are drawn by code into the cards.

const KTheme := preload("res://ui/kwezt_theme.gd")
const Charts := preload("res://ui/charts.gd")
const BADGE_TILE := preload("res://ui/components/badge_tile.tscn")

var main: Node


func setup(m: Node) -> void:
	main = m
	var summary: Dictionary = main.rewards_call("summary")
	var stats: Dictionary = main.rewards_call("stats", {"weeks": 26})
	var badges: Dictionary = main.rewards_call("badges")
	_level(summary)
	_week(stats)
	_heatmap(stats)
	_bars(stats)
	_badges(badges.get("badges", []))


func _level(s: Dictionary) -> void:
	%LevelCard.title_text = "Level %d · %s" % [int(s.get("level", 1)), s.get("level_title", "")]
	var lo := int(s.get("floor", 0))
	var hi := maxi(int(s.get("next", 1)), lo + 1)
	var xp := int(s.get("xp", 0))
	var badge := Charts.LevelBadge.new()
	%BadgeSlot.add_child(badge)
	badge.setup(int(s.get("level", 1)), float(xp - lo) / float(hi - lo), s.get("equipped", {}).get("frame"))
	if s.get("title") == null:
		%Title.free()   # no title earned yet
	else:
		%Title.text = str(s["title"])
	%XP.text = "%d XP" % xp
	var bar: ProgressBar = %XPBar
	bar.max_value = hi - lo
	bar.value = clampi(xp - lo, 0, hi - lo)
	var fill := StyleBoxFlat.new()
	fill.bg_color = KTheme.GOLD
	fill.set_corner_radius_all(7)
	var back := StyleBoxFlat.new()
	back.bg_color = Color(KTheme.TEXT, 0.12)
	back.set_corner_radius_all(7)
	bar.add_theme_stylebox_override("fill", fill)
	bar.add_theme_stylebox_override("background", back)
	%ToNext.text = "%d XP to level %d" % [hi - xp, int(s.get("level", 1)) + 1]


func _week(st: Dictionary) -> void:
	var w: Dictionary = st.get("week", {})
	var grade := str(w.get("grade", "-"))
	var gcol: Color = {"S": KTheme.GOLD, "A": KTheme.GOOD, "B": KTheme.GOOD, "C": KTheme.TEXT, "D": KTheme.BAD}.get(grade, KTheme.MUTED)
	var none := Color(0, 0, 0, 0)
	%Grade.show_value(grade, "grade", gcol)
	%Done.show_value(str(int(w.get("done", 0))), "done")
	%Missed.show_value(str(int(w.get("missed", 0))), "missed", KTheme.BAD if int(w.get("missed", 0)) > 0 else none)
	%Favor.show_value("+%d" % int(w.get("favor", 0)), "Favor", KTheme.GOLD)
	%Streak.show_value(str(int(st.get("streak", 0))), "days in a row")
	%BestRun.show_value(str(int(st.get("best_streak", 0))), "best run")
	%BestDay.show_value(str(int(st.get("best_day", 0))), "best day")
	%AllTime.show_value(str(int(st.get("total_done", 0))), "all time")
	%Focused.show_value("%dh" % int(int(st.get("focus_minutes", 0)) / 60), "focused")


func _heatmap(st: Dictionary) -> void:
	var h := Charts.DayHeatmap.new()
	h.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	%HeatmapCard.column.add_child(h)
	h.setup(str(st.get("start", "")), st.get("done", []), KTheme.GOLD)


func _bars(st: Dictionary) -> void:
	var wk: Dictionary = st.get("weeks", {})
	var b := Charts.WeekBars.new()
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	%BarsCard.column.add_child(b)
	b.setup(str(wk.get("start", "")), wk.get("favor", []), wk.get("debt", []))


func _badges(list: Array) -> void:
	var earned := list.filter(func(b): return int(b.get("tier", 0)) > 0).size()
	%BadgesCard.title_text = "Trophy case: %d of %d" % [earned, list.size()]
	for b in list:
		var tier := int(b.get("tier", 0))
		var nxt = b.get("next")
		var tile: VBoxContainer = BADGE_TILE.instantiate()
		%Badges.add_child(tile)
		tile.show_badge(str(b.get("name")),
			"%d / %d" % [int(b.get("value", 0)), int(nxt)] if nxt != null else "Gold",
			"%s: %d%s" % [b.get("desc", ""), int(b.get("value", 0)), (" (next at %d)" % int(nxt)) if nxt != null else " (gold!)"],
			tier)
