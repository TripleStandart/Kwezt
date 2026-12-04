@tool
class_name BarChart
extends Control
## Simple vertical bars with an optional label under each and the value on the highest bar.
## Has no Kwezt code in it, so it can be copied into any Godot 4 project.
##
##   var b := BarChart.new()
##   b.values = [3, 5, 0, 2]
##   b.labels = ["M", "T", "W", "T"]
##   b.custom_minimum_size = Vector2(0, 120)

@export var bar_color := Color("f2b84b")
@export var last_color := Color("ffd27a")
@export var zero_color := Color(1, 1, 1, 0.08)
@export var text_color := Color(1, 1, 1, 0.55)
@export var font_size := 12
@export var gap := 4.0
@export var corner := 3.0

var values: Array = []:
	set(v):
		values = v
		queue_redraw()
var labels: Array = []:
	set(v):
		labels = v
		queue_redraw()
## Tooltip text per bar (optional).
var tips: Array = []


func _draw() -> void:
	if values.is_empty():
		return
	var font := get_theme_default_font()
	var label_h := (font_size + 4.0) if not labels.is_empty() else 0.0
	var top_h := font_size + 4.0
	var h := size.y - label_h - top_h
	var w := (size.x - gap * (values.size() - 1)) / values.size()
	var most := 0.0
	for v in values:
		most = maxf(most, float(v))
	var sb := StyleBoxFlat.new()
	sb.corner_radius_top_left = int(corner)
	sb.corner_radius_top_right = int(corner)
	for i in values.size():
		var v := float(values[i])
		var x := i * (w + gap)
		var bh := maxf(2.0, h * (v / most)) if most > 0.0 and v > 0.0 else 2.0
		sb.bg_color = zero_color if v <= 0.0 else (last_color if i == values.size() - 1 else bar_color)
		draw_style_box(sb, Rect2(x, top_h + h - bh, w, bh))
		if v > 0.0 and v == most:
			draw_string(font, Vector2(x, top_h - 3), str(int(v)) if v == int(v) else "%.1f" % v, HORIZONTAL_ALIGNMENT_CENTER, w, font_size, text_color)
		if i < labels.size():
			draw_string(font, Vector2(x, size.y - 3), str(labels[i]), HORIZONTAL_ALIGNMENT_CENTER, w, font_size, text_color)


func _get_tooltip(at: Vector2) -> String:
	if values.is_empty():
		return tooltip_text
	var w := (size.x - gap * (values.size() - 1)) / values.size()
	var i := int(at.x / (w + gap))
	if i >= 0 and i < tips.size():
		return str(tips[i])
	return tooltip_text


func _notification(what: int) -> void:
	if what == NOTIFICATION_RESIZED:
		queue_redraw()
