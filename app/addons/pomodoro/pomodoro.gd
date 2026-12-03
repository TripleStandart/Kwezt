class_name Pomodoro
extends Node
## A focus timer: rounds of focus_minutes, breaks of break_minutes. No UI and no saving; connect
## the signals to your own screen and log. It keeps running while screens are rebuilt, so put it
## somewhere long-lived (the main scene, or an autoload).
##
##   var p := Pomodoro.new()
##   add_child(p)
##   p.tick.connect(func(left): label.text = Pomodoro.clock_text(left))
##   p.round_ended.connect(func(kind, start_ms, minutes, completed): save(kind, minutes))
##   p.start_focus()

## Every second while running: seconds left.
signal tick(seconds_left: int)
## A round ended, either on time (completed) or stopped early. kind is "focus" or "break".
signal round_ended(kind: String, start_ms: int, minutes: int, completed: bool)
signal started(kind: String)

@export_range(1, 180) var focus_minutes := 25
@export_range(1, 60) var break_minutes := 5

## Milliseconds "now". Replace for tests or to follow another clock (Kwezt uses its core's).
var clock: Callable = func() -> int: return int(Time.get_unix_time_from_system() * 1000.0)

var running := false
var is_break := false
var start_ms := 0
var end_ms := 0
var _timer := Timer.new()


func _ready() -> void:
	_timer.wait_time = 1.0
	_timer.timeout.connect(_on_tick)
	add_child(_timer)


func start_focus() -> void:
	_start(false)


func start_break() -> void:
	_start(true)


## Stops the current round early; round_ended reports the whole minutes so far.
func stop() -> void:
	if not running:
		return
	_end(false)


func seconds_left() -> int:
	if not running:
		return (break_minutes if is_break else focus_minutes) * 60
	return maxi(0, int((end_ms - int(clock.call())) / 1000))


func kind() -> String:
	return "break" if is_break else "focus"


## "25:00" style text for a number of seconds.
static func clock_text(seconds: int) -> String:
	return "%02d:%02d" % [seconds / 60, seconds % 60]


func _start(brk: bool) -> void:
	if running:
		_end(false)
	running = true
	is_break = brk
	start_ms = int(clock.call())
	end_ms = start_ms + (break_minutes if brk else focus_minutes) * 60000
	_timer.start()
	started.emit(kind())
	tick.emit(seconds_left())


func _on_tick() -> void:
	if not running:
		return
	if int(clock.call()) >= end_ms:
		_end(true)
	else:
		tick.emit(seconds_left())


func _end(completed: bool) -> void:
	var minutes := int(round((int(clock.call()) - start_ms) / 60000.0))
	running = false
	_timer.stop()
	round_ended.emit(kind(), start_ms, minutes, completed)
