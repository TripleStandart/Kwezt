class_name Pomodoro
extends Node
## A focus timer with flows: rounds of focus_minutes with short breaks in between; after
## rounds_per_flow focus rounds the flow is finished and a long break follows. No UI and no
## saving; connect the signals to your own screen and log. It keeps running while screens are
## rebuilt, so put it somewhere long-lived (the main scene, or an autoload).
##
##   var p := Pomodoro.new()
##   add_child(p)
##   p.tick.connect(func(left): label.text = Pomodoro.clock_text(left))
##   p.round_ended.connect(func(kind, start_ms, minutes, completed): save(kind, minutes))
##   p.flow_finished.connect(func(rounds, minutes): celebrate())
##   p.start_focus()
##
## kind is "focus", "break" or "long_break".

## Every second while running: seconds left.
signal tick(seconds_left: int)
## A round ended, either on time (completed) or stopped early.
signal round_ended(kind: String, start_ms: int, minutes: int, completed: bool)
signal started(kind: String)
## The last focus round of a flow ended on time: `rounds` focus rounds, `minutes` of focus.
signal flow_finished(rounds: int, minutes: int)

@export_range(1, 180) var focus_minutes := 25
@export_range(1, 60) var break_minutes := 5
@export_range(1, 90) var long_break_minutes := 15
## Focus rounds in one flow; after the last one comes the long break.
@export_range(1, 12) var rounds_per_flow := 4
## Start the (short or long) break by itself when a focus round ends.
@export var auto_start_breaks := true
## Start the next focus round by itself when a break ends.
@export var auto_start_focus := false

## Milliseconds "now". Replace for tests or to follow another clock (Kwezt uses its core's).
var clock: Callable = func() -> int: return int(Time.get_unix_time_from_system() * 1000.0)

var running := false
var is_break := false
var is_long_break := false
var start_ms := 0
var end_ms := 0
## Focus rounds finished in the current flow (0 .. rounds_per_flow).
var rounds_done := 0
## Focus minutes in the current flow.
var flow_minutes := 0
var _timer := Timer.new()


func _ready() -> void:
	_timer.wait_time = 1.0
	_timer.timeout.connect(_on_tick)
	add_child(_timer)


## Settings as a Dictionary (to save them), and back.
func get_settings() -> Dictionary:
	return {"focus": focus_minutes, "break": break_minutes, "long_break": long_break_minutes,
		"rounds": rounds_per_flow, "auto_breaks": auto_start_breaks, "auto_focus": auto_start_focus}


func apply_settings(d: Dictionary) -> void:
	focus_minutes = clampi(int(d.get("focus", focus_minutes)), 1, 180)
	break_minutes = clampi(int(d.get("break", break_minutes)), 1, 60)
	long_break_minutes = clampi(int(d.get("long_break", long_break_minutes)), 1, 90)
	rounds_per_flow = clampi(int(d.get("rounds", rounds_per_flow)), 1, 12)
	auto_start_breaks = bool(d.get("auto_breaks", auto_start_breaks))
	auto_start_focus = bool(d.get("auto_focus", auto_start_focus))


func start_focus() -> void:
	if rounds_done >= rounds_per_flow:
		reset_flow()
	_start(false, false)


## Starts the break that is due: the long one after the last round of a flow.
func start_break() -> void:
	_start(true, rounds_done >= rounds_per_flow)


## Stops the current round early; round_ended reports the whole minutes so far.
func stop() -> void:
	if not running:
		return
	_end(false)


## Starts counting rounds from zero again.
func reset_flow() -> void:
	rounds_done = 0
	flow_minutes = 0


func seconds_left() -> int:
	if not running:
		return focus_minutes * 60
	return maxi(0, int((end_ms - int(clock.call())) / 1000))


## 0.0 at the start of the round, 1.0 at its end.
func progress() -> float:
	if not running:
		return 0.0
	var total := float(end_ms - start_ms)
	return clampf(1.0 - (end_ms - int(clock.call())) / total, 0.0, 1.0) if total > 0.0 else 0.0


func kind() -> String:
	return ("long_break" if is_long_break else "break") if is_break else "focus"


## True when the next focus round is the last of the flow.
func next_is_last() -> bool:
	return rounds_done == rounds_per_flow - 1


## "25:00" style text for a number of seconds.
static func clock_text(seconds: int) -> String:
	return "%02d:%02d" % [seconds / 60, seconds % 60]


func _length(brk: bool, long: bool) -> int:
	if not brk:
		return focus_minutes
	return long_break_minutes if long else break_minutes


func _start(brk: bool, long: bool) -> void:
	if running:
		_end(false)
	running = true
	is_break = brk
	is_long_break = brk and long
	start_ms = int(clock.call())
	end_ms = start_ms + _length(brk, long) * 60000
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
	var k := kind()
	var was_long := is_long_break
	running = false
	_timer.stop()
	if k == "focus":
		flow_minutes += minutes
		if completed:
			rounds_done += 1
	round_ended.emit(k, start_ms, minutes, completed)
	if not completed:
		return
	if k == "focus":
		if rounds_done >= rounds_per_flow:
			flow_finished.emit(rounds_done, flow_minutes)
		if auto_start_breaks:
			start_break()
	else:
		if was_long:
			reset_flow()
		if auto_start_focus:
			start_focus()
