extends RefCounted
## Small, light charts drawn with Control._draw (no textures): a GitHub-style heatmap, weekly
## Favor/Debt bars and the level badge. Colours follow the active app look.

const KTheme := preload("res://ui/kwezt_theme.gd")


## Days as squares: columns are weeks (Monday on top), colour = how much you did that day.
class DayHeatmap extends Control:
	var start := ""            # YYYY-MM-DD, a Monday
	var values: Array = []     # one number per day from start
	var color := Color("f2b84b")
	var cell := 0.0            # 0 = fit the width
	var show_months := true
	var show_days := true
	var _max := 1

	func setup(p_start: String, p_values: Array, p_color: Color) -> void:
		start = p_start
		values = p_values
		color = p_color
		_max = 1
		for v in values:
			_max = maxi(_max, int(v))
		mouse_filter = Control.MOUSE_FILTER_PASS
		_resize()
		queue_redraw()

	func _notification(what: int) -> void:
		if what == NOTIFICATION_RESIZED:
			_resize()

	func _cols() -> int:
		return int(ceil(values.size() / 7.0))

	func _left() -> float:
		return 30.0 if show_days else 0.0

	func _top() -> float:
		return 18.0 if show_months else 0.0

	func _cell() -> float:
		if cell > 0.0:
			return cell
		var w := size.x - _left()
		return clampf(w / maxf(_cols(), 1.0), 6.0, 26.0)

	func _resize() -> void:
		var c := _cell()
		var want := _top() + c * 7.0
		if absf(custom_minimum_size.y - want) > 0.5:
			custom_minimum_size.y = want

	func _draw() -> void:
		var c := _cell()
		var gap := maxf(1.0, c * 0.14)
		var font := get_theme_default_font()
		var empty := Color(KTheme.TEXT, 0.07)
		var d0 := Time.get_unix_time_from_datetime_string(start + "T12:00:00") if not start.is_empty() else 0
		var last_month := -1
		for i in values.size():
			var col := i / 7
			var row := i % 7
			var v := int(values[i])
			var r := Rect2(_left() + col * c, _top() + row * c, c - gap, c - gap)
			var fill := empty
			if v > 0:
				fill = color.lerp(color.lightened(0.35), 0.0)
				fill.a = 0.28 + 0.72 * clampf(float(v) / float(maxi(_max, 4)), 0.0, 1.0)
			draw_rect(r, fill)
			if show_months and row == 0:
				var dt := Time.get_datetime_dict_from_unix_time(d0 + i * 86400)
				if dt.month != last_month:
					if last_month != -1 or dt.day <= 7:
						draw_string(font, Vector2(r.position.x, 13), ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][dt.month - 1], HORIZONTAL_ALIGNMENT_LEFT, -1, 12, KTheme.MUTED)
					last_month = dt.month
		if show_days:
			for row in [0, 2, 4]:
				draw_string(font, Vector2(0, _top() + row * c + c * 0.8), ["Mon", "", "Wed", "", "Fri"][row], HORIZONTAL_ALIGNMENT_LEFT, -1, 11, KTheme.MUTED)

	func _get_tooltip(at: Vector2) -> String:
		var c := _cell()
		var col := int((at.x - _left()) / c)
		var row := int((at.y - _top()) / c)
		var i := col * 7 + row
		if col < 0 or row < 0 or row > 6 or i >= values.size():
			return ""
		var d0 := Time.get_unix_time_from_datetime_string(start + "T12:00:00")
		return "%s: %d" % [Time.get_date_string_from_unix_time(d0 + i * 86400), int(values[i])]


## Favor earned (up) and Debt (down) per week.
class WeekBars extends Control:
	var favor: Array = []
	var debt: Array = []
	var start := ""

	func setup(p_start: String, p_favor: Array, p_debt: Array) -> void:
		start = p_start
		favor = p_favor
		debt = p_debt
		custom_minimum_size.y = 170
		mouse_filter = Control.MOUSE_FILTER_PASS
		queue_redraw()

	func _draw() -> void:
		var n := favor.size()
		if n == 0:
			return
		var font := get_theme_default_font()
		var top := 16.0
		var bottom := size.y - 18.0
		var maxf_ := 1.0
		var maxd := 1.0
		for v in favor:
			maxf_ = maxf(maxf_, float(v))
		for v in debt:
			maxd = maxf(maxd, float(v))
		var scale := maxf(maxf_, maxd * 1.5)
		var zero := top + (bottom - top) * (maxf_ / (maxf_ + maxd)) if maxd > 1.0 else bottom
		var bw := size.x / n
		draw_line(Vector2(0, zero), Vector2(size.x, zero), Color(KTheme.TEXT, 0.15), 1.0)
		for i in n:
			var x := i * bw + bw * 0.18
			var w := bw * 0.64
			var hf := (zero - top) * float(favor[i]) / maxf_ if maxf_ > 0 else 0.0
			var col := KTheme.GOLD if i == n - 1 else Color(KTheme.GOLD, 0.65)
			draw_rect(Rect2(x, zero - hf, w, hf), col)
			if int(favor[i]) > 0 and (i == n - 1 or hf > 20):
				draw_string(font, Vector2(x, zero - hf - 3), str(int(favor[i])), HORIZONTAL_ALIGNMENT_CENTER, w, 11, KTheme.TEXT)
			if i < debt.size() and int(debt[i]) > 0:
				var hd := (bottom - zero) * float(debt[i]) / maxd
				draw_rect(Rect2(x, zero, w, hd), Color(KTheme.BAD, 0.8))
			if i % 2 == (n - 1) % 2:
				var label := "now" if i == n - 1 else "-%dw" % (n - 1 - i)
				draw_string(font, Vector2(i * bw, size.y - 3), label, HORIZONTAL_ALIGNMENT_CENTER, bw, 11, KTheme.MUTED)
		var _unused := scale


## The level badge: a ring filled by progress to the next level, the level number inside,
## and the equipped frame (silver, gold, aurora) around it.
class LevelBadge extends Control:
	var level := 1
	var progress := 0.0
	var frame := ""
	var _t := 0.0

	func setup(p_level: int, p_progress: float, p_frame) -> void:
		level = p_level
		progress = clampf(p_progress, 0.0, 1.0)
		frame = str(p_frame) if p_frame != null else ""
		mouse_filter = Control.MOUSE_FILTER_PASS
		set_process(frame == "frame:aurora")
		queue_redraw()

	func _process(delta: float) -> void:
		_t += delta
		queue_redraw()

	func _draw() -> void:
		var r := minf(size.x, size.y) / 2.0 - 4.0
		var c := size / 2.0
		var ring := maxf(4.0, r * 0.16)
		match frame:
			"frame:silver":
				draw_arc(c, r + 1, 0, TAU, 64, Color("c9d1d9"), 3.0, true)
			"frame:gold":
				draw_arc(c, r + 1, 0, TAU, 64, Color("f2c14e"), 4.0, true)
			"frame:aurora":
				for i in 48:
					var a0 := TAU * i / 48.0
					var col := Color.from_hsv(fmod(i / 48.0 + _t * 0.15, 1.0), 0.55, 1.0)
					draw_arc(c, r + 1, a0, a0 + TAU / 48.0 + 0.02, 3, col, 4.0, true)
		draw_circle(c, r - ring, KTheme.CARD.lightened(0.06))
		draw_arc(c, r - ring / 2.0, 0, TAU, 64, Color(KTheme.TEXT, 0.1), ring, true)
		if progress > 0.0:
			draw_arc(c, r - ring / 2.0, -PI / 2, -PI / 2 + TAU * progress, 64, KTheme.GOLD, ring, true)
		var font := get_theme_default_font()
		var fs := int(r * 0.8)
		draw_string(font, Vector2(c.x - r, c.y + fs * 0.35), str(level), HORIZONTAL_ALIGNMENT_CENTER, r * 2.0, fs, KTheme.TEXT)
		draw_string(font, Vector2(c.x - r, c.y - fs * 0.55), "LV", HORIZONTAL_ALIGNMENT_CENTER, r * 2.0, maxi(9, int(fs * 0.3)), KTheme.MUTED)
