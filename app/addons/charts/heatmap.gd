@tool
class_name Heatmap
extends Control
## A GitHub-style calendar heatmap: one square per day, weeks as columns, Monday on top.
## Values go from 0.0 (nothing) to 1.0 (all done); a negative value means "no data / not due"
## and is drawn faint. Has no Kwezt code in it, so it can be copied into any Godot 4 project.
##
##   var h := Heatmap.new()
##   h.first_weekday = 3          # the first value is a Wednesday (0 = Monday)
##   h.values = [0.0, 1.0, 0.5, -1.0, ...]
##   h.labels = ["2026-12-01: 2 of 3", ...]   # optional, shown as tooltip per square
##   h.rows = 1                   # one long strip instead of a calendar grid

## Weekday of the first value: 0 = Monday ... 6 = Sunday (ignored when rows == 1).
@export var first_weekday := 0:
	set(v):
		first_weekday = clampi(v, 0, 6)
		_resize()
@export var cell := 14.0:
	set(v):
		cell = v
		_resize()
@export var gap := 3.0:
	set(v):
		gap = v
		_resize()
## 7 = calendar grid (weeks as columns); 1 = a single strip of days.
@export_range(1, 7) var rows := 7:
	set(v):
		rows = v
		_resize()
@export var empty_color := Color(1, 1, 1, 0.07)
@export var low_color := Color("4a3b1c")
@export var high_color := Color("f2b84b")
## Drawn for values < 0 (not due that day).
@export var none_color := Color(1, 1, 1, 0.025)
## Outline for the last square (today).
@export var today_outline := Color(1, 1, 1, 0.7)
@export var corner := 3.0

var values: Array = []:
	set(v):
		values = v
		_resize()
var labels: Array = []


func _resize() -> void:
	custom_minimum_size = Vector2(_cols() * (cell + gap) - gap, rows * (cell + gap) - gap) if not values.is_empty() else Vector2.ZERO
	queue_redraw()


func _cols() -> int:
	var lead := first_weekday if rows == 7 else 0
	return int(ceil(float(values.size() + lead) / rows))


func _pos(i: int) -> Vector2:
	var n := i + (first_weekday if rows == 7 else 0)
	return Vector2(int(n / rows) * (cell + gap), (n % rows) * (cell + gap))


func color_for(v: float) -> Color:
	if v < 0.0:
		return none_color
	if v <= 0.0:
		return empty_color
	return low_color.lerp(high_color, clampf(v, 0.0, 1.0))


func _draw() -> void:
	var sb := StyleBoxFlat.new()
	sb.set_corner_radius_all(int(corner))
	for i in values.size():
		sb.bg_color = color_for(float(values[i]))
		var r := Rect2(_pos(i), Vector2(cell, cell))
		draw_style_box(sb, r)
	if not values.is_empty() and today_outline.a > 0.0:
		draw_rect(Rect2(_pos(values.size() - 1), Vector2(cell, cell)).grow(1), today_outline, false, 1.5)


func _get_tooltip(at: Vector2) -> String:
	for i in values.size():
		if Rect2(_pos(i), Vector2(cell, cell)).grow(gap * 0.5).has_point(at):
			return str(labels[i]) if i < labels.size() else ""
	return tooltip_text
