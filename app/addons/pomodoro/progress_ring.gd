@tool
class_name ProgressRing
extends Container
## A ring that fills clockwise from the top (0.0 .. 1.0), with its children centred inside
## (put the clock label in it). Optional dots under the ring show rounds, e.g. 2 of 4.
## Has no Kwezt code in it, so it can be copied into any Godot 4 project.
##
##   var ring := ProgressRing.new()
##   ring.add_child(clock_label)
##   ring.value = 0.25
##   ring.dots = 4; ring.dots_filled = 1

@export_range(0.0, 1.0) var value := 0.0:
	set(v):
		value = clampf(v, 0.0, 1.0)
		queue_redraw()
@export var diameter := 230.0:
	set(v):
		diameter = v
		update_minimum_size()
		queue_redraw()
@export var thickness := 12.0
@export var track_color := Color(1, 1, 1, 0.08)
@export var fill_color := Color("f2b84b"):
	set(v):
		fill_color = v
		queue_redraw()
## Small round markers around the ring (0 = none).
@export var dots := 0:
	set(v):
		dots = v
		queue_redraw()
@export var dots_filled := 0:
	set(v):
		dots_filled = v
		queue_redraw()
## 0..1: a soft glow that can be animated (e.g. pulse when a round ends).
@export var glow := 0.0:
	set(v):
		glow = v
		queue_redraw()


func _get_minimum_size() -> Vector2:
	return Vector2(diameter, diameter)


func _notification(what: int) -> void:
	if what == NOTIFICATION_SORT_CHILDREN:
		for c in get_children():
			if c is Control:
				var cs: Vector2 = (c as Control).get_combined_minimum_size()
				fit_child_in_rect(c, Rect2((size - cs) * 0.5, cs))
	elif what == NOTIFICATION_RESIZED:
		queue_redraw()


func _draw() -> void:
	var center := size * 0.5
	var r := minf(size.x, size.y) * 0.5 - thickness * 0.5 - 2.0
	if glow > 0.0:
		for i in 4:
			draw_arc(center, r, 0, TAU, 96, Color(fill_color, 0.07 * glow), thickness + 8.0 * (i + 1), true)
	draw_arc(center, r, 0, TAU, 96, track_color, thickness, true)
	if value > 0.0:
		var start := -PI / 2.0
		draw_arc(center, r, start, start + TAU * value, maxi(8, int(96 * value)), fill_color, thickness, true)
		# A bright head on the moving end.
		var head := center + Vector2(cos(start + TAU * value), sin(start + TAU * value)) * r
		draw_circle(head, thickness * 0.75, fill_color.lightened(0.3))
	if dots > 0:
		var dr := r - thickness - 10.0
		for i in dots:
			var a := -PI / 2.0 + TAU * i / dots
			var p := center + Vector2(cos(a), sin(a)) * dr
			if i < dots_filled:
				draw_circle(p, 5.0, fill_color)
			else:
				draw_arc(p, 4.5, 0, TAU, 16, Color(fill_color, 0.5), 1.5, true)
