class_name IdleGovernor
extends Node
## Keeps an app light on CPU, GPU and battery. Add one to your main scene (or as an autoload).
##
## - Turns on low-processor mode: Godot only redraws when something on screen changes.
## - Caps the frame rate while the user is active (active_fps) and lowers it further after
##   idle_seconds without input (idle_fps).
## - In the background (window unfocused, minimised or app paused on a phone) drops to
##   background_fps; physics ticks are lowered too.
## Animations and tweens still run; they just draw fewer frames while idle.

signal state_changed(state: String)   # "active", "idle" or "background"

@export var active_fps := 60
@export var idle_fps := 20
@export var background_fps := 2
@export var idle_seconds := 8.0
## Sleep between frames in low-processor mode, in microseconds (Godot default 6900).
@export var low_processor_sleep_usec := 8000
## Physics ticks per second while in the background (0 = leave unchanged).
@export var background_physics_ticks := 1

var state := "active"
var _last_input_ms := 0
var _physics_ticks := 0


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	OS.low_processor_usage_mode = true
	OS.low_processor_usage_mode_sleep_usec = low_processor_sleep_usec
	_physics_ticks = Engine.physics_ticks_per_second
	_last_input_ms = Time.get_ticks_msec()
	_set_state("active")
	var t := Timer.new()
	t.wait_time = 1.0
	t.timeout.connect(_check_idle)
	add_child(t)
	t.start()


func _input(event: InputEvent) -> void:
	if event is InputEventMouseMotion or event is InputEventMouseButton or event is InputEventKey \
			or event is InputEventScreenTouch or event is InputEventScreenDrag or event is InputEventJoypadButton:
		_last_input_ms = Time.get_ticks_msec()
		if state == "idle":
			_set_state("active")


## Call this when something should animate smoothly although the user is not touching the
## app (for example a banner appears): the governor stays "active" for idle_seconds.
func poke() -> void:
	_last_input_ms = Time.get_ticks_msec()
	if state == "idle":
		_set_state("active")


func _notification(what: int) -> void:
	match what:
		NOTIFICATION_APPLICATION_FOCUS_OUT, NOTIFICATION_APPLICATION_PAUSED:
			_set_state("background")
		NOTIFICATION_APPLICATION_FOCUS_IN, NOTIFICATION_APPLICATION_RESUMED:
			_last_input_ms = Time.get_ticks_msec()
			_set_state("active")


func _check_idle() -> void:
	if state == "active" and Time.get_ticks_msec() - _last_input_ms > idle_seconds * 1000.0:
		_set_state("idle")


func _set_state(s: String) -> void:
	var changed := s != state
	state = s
	match s:
		"active":
			Engine.max_fps = active_fps
		"idle":
			Engine.max_fps = idle_fps
		"background":
			Engine.max_fps = background_fps
	if background_physics_ticks > 0:
		Engine.physics_ticks_per_second = background_physics_ticks if s == "background" else _physics_ticks
	if changed:
		state_changed.emit(s)
