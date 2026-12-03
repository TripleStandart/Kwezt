@tool
class_name Toast
extends PanelContainer
## A pop-up banner ("toast") across the top of its parent: fades in, stays, fades out.
## Messages shown while one is visible wait in a queue. Tap it to dismiss early.
## It never steals input from what is underneath except for the tap on itself.
##
##   var toast := Toast.new()
##   add_child(toast)
##   toast.show_message("Quest complete!  +20 Favor")
##   toast.show_message("Saved", 1.5, Color.SEA_GREEN)

signal shown(text: String)
signal dismissed

## How long a message stays, in seconds, when show_message gets no duration.
@export var default_seconds := 3.5
@export var fade_in := 0.25
@export var fade_out := 0.4
@export var background := Color("f2b84b"):
	set(v): background = v; _restyle()
@export var text_color := Color("16141f"):
	set(v): text_color = v; _restyle()
@export_range(8, 64) var font_size := 24:
	set(v): font_size = v; _restyle()
@export_range(0, 40) var corner_radius := 14:
	set(v): corner_radius = v; _restyle()
## Distance from the top and the sides of the parent, in pixels.
@export var margin := Vector2(24, 30)
## Longest queue; older waiting messages are dropped beyond this.
@export var max_queue := 4

var label := Label.new()
var _queue: Array = []
var _tween: Tween
var _style := StyleBoxFlat.new()


func _init() -> void:
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	add_child(label)
	visible = false
	mouse_filter = Control.MOUSE_FILTER_STOP
	_style.content_margin_left = 18
	_style.content_margin_right = 18
	_style.content_margin_top = 12
	_style.content_margin_bottom = 12
	add_theme_stylebox_override("panel", _style)
	_restyle()


func _ready() -> void:
	anchor_left = 0.0
	anchor_right = 1.0
	offset_left = margin.x
	offset_right = -margin.x
	offset_top = margin.y
	z_index = 100


func _restyle() -> void:
	_style.bg_color = background
	_style.set_corner_radius_all(corner_radius)
	label.add_theme_color_override("font_color", text_color)
	label.add_theme_font_size_override("font_size", font_size)


## Shows `text` for `seconds` (default_seconds when <= 0). `color` overrides the background
## for this message only.
func show_message(text: String, seconds := 0.0, color := Color(0, 0, 0, 0)) -> void:
	_queue.append([text, seconds if seconds > 0.0 else default_seconds, color])
	while _queue.size() > max_queue:
		_queue.pop_front()
	if not visible:
		_next()


func is_busy() -> bool:
	return visible


## Hides the current message now; the next queued one (if any) follows.
func dismiss() -> void:
	if _tween:
		_tween.kill()
	_finish()


func _next() -> void:
	if _queue.is_empty():
		return
	var item: Array = _queue.pop_front()
	label.text = item[0]
	_style.bg_color = item[2] if (item[2] as Color).a > 0.0 else background
	visible = true
	modulate.a = 0.0
	shown.emit(item[0])
	if _tween:
		_tween.kill()
	_tween = create_tween()
	_tween.tween_property(self, "modulate:a", 1.0, fade_in)
	_tween.tween_interval(item[1])
	_tween.tween_property(self, "modulate:a", 0.0, fade_out)
	_tween.tween_callback(_finish)


func _finish() -> void:
	visible = false
	_style.bg_color = background
	dismissed.emit()
	_next.call_deferred()


func _gui_input(event: InputEvent) -> void:
	var tap: bool = (event is InputEventMouseButton and event.pressed) or (event is InputEventScreenTouch and event.pressed)
	if tap and visible:
		accept_event()
		dismiss()
