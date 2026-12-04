class_name TouchGuard
extends Node
## Phone-style scrolling for every ScrollContainer in the app: a finger that moves is a scroll,
## a finger that lifts without moving is a tap. This is the "touch slop" rule Android and iOS
## use everywhere (ViewConfiguration.getScaledTouchSlop on Android):
##
## - A touch inside a scrollable area is held back until the finger either lifts (a tap: the
##   control under it gets the press and release, so buttons click, text boxes open the
##   keyboard, tick boxes toggle) or moves more than `slop` pixels.
## - Moving mostly up or down scrolls, with a fling after letting go. Text boxes, sliders,
##   buttons and drop-downs under the finger never react, so scrolling never opens the keyboard
##   or moves a slider by accident.
## - Moving mostly sideways on a slider moves the slider (and only then). Sideways on a
##   horizontal scroller (a tab strip) scrolls it.
##
## Only touch input is guarded (mouse events Godot makes from touches); a real mouse and
## keyboard on a computer work as usual. Add one TouchGuard anywhere in the tree (the main scene
## or an autoload); it finds ScrollContainers by itself, also ones added later.

signal tapped(position: Vector2)

## Movement in pixels before a touch counts as a drag (about 8 dp on a phone).
@export var slop := 12.0
## How much faster than the other direction a drag must be to count as sideways.
@export var sideways_bias := 1.2
## How quickly a fling slows down (share of speed left after one second).
@export_range(0.001, 0.5) var fling_friction := 0.04
## Also guard real mouse clicks (for testing on a computer).
@export var guard_mouse := false
## Groups of full-screen popups: a touch on one of them never scrolls what lies underneath.
@export var modal_groups: PackedStringArray = ["touch_guard_modal"]

enum { IDLE, HELD, SCROLL_V, SCROLL_H, PASS }

var state := IDLE
var _scrolls: Array[ScrollContainer] = []
var _held: Array[InputEvent] = []
var _start := Vector2.ZERO
var _last := Vector2.ZERO
var _last_ms := 0
var _velocity := 0.0
var _target: ScrollContainer = null
var _fling_target: ScrollContainer = null
var _fling_horizontal := false
var _replaying := false


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	get_tree().node_added.connect(_on_node_added)
	for n in get_tree().root.find_children("*", "ScrollContainer", true, false):
		_on_node_added(n)
	set_process(false)


func _on_node_added(n: Node) -> void:
	if n is ScrollContainer and not n in _scrolls:
		_scrolls.append(n)
		n.tree_exiting.connect(func(): _scrolls.erase(n))


func _guarded(ev: InputEvent) -> bool:
	if ev is InputEventScreenTouch or ev is InputEventScreenDrag:
		return true
	if ev is InputEventMouseButton or ev is InputEventMouseMotion:
		return guard_mouse or ev.device == InputEvent.DEVICE_ID_EMULATION
	return false


func _input(ev: InputEvent) -> void:
	if _replaying or not _guarded(ev):
		return
	var is_mouse := ev is InputEventMouseButton or ev is InputEventMouseMotion
	if ev is InputEventMouseButton and ev.button_index != MOUSE_BUTTON_LEFT:
		return
	var pressed: bool = (ev is InputEventMouseButton or ev is InputEventScreenTouch) and ev.pressed
	var released: bool = (ev is InputEventMouseButton or ev is InputEventScreenTouch) and not ev.pressed
	var moved: bool = ev is InputEventMouseMotion or ev is InputEventScreenDrag
	match state:
		IDLE:
			if pressed and is_mouse:
				_target = _scroll_at(ev.position, true)
				if _target == null:
					return
				_stop_fling()
				state = HELD
				_start = ev.position
				_last = ev.position
				_last_ms = Time.get_ticks_msec()
				_velocity = 0.0
				_held.append(ev)
				_handled()
			elif pressed and _scroll_at(ev.position, true) != null:
				_held.append(ev)   # the raw touch arrives next to the mouse press
				_handled()
		HELD:
			_held.append(ev)
			_handled()
			if released and is_mouse:
				state = IDLE
				_replay()
				tapped.emit(_start)
			elif moved and is_mouse:
				var d: Vector2 = ev.position - _start
				if d.length() > slop:
					_decide(d)
					_track(ev.position)
		SCROLL_V, SCROLL_H:
			_handled()
			if moved and is_mouse:
				_track(ev.position)
			elif released and is_mouse:
				_fling_horizontal = state == SCROLL_H
				state = IDLE
				_fling_target = _target
				if absf(_velocity) > 50.0 and _fling_target:
					set_process(true)
				_held.clear()
		PASS:
			if released and is_mouse:
				state = IDLE
				_held.clear()


func _decide(d: Vector2) -> void:
	var sideways := absf(d.x) > absf(d.y) * sideways_bias
	if sideways and _slider_at(_start, _target) != null:
		state = PASS
		_replay()
		return
	if sideways:
		var h := _scroll_at(_start, false)
		if h:
			_target = h
			state = SCROLL_H
			_held.clear()
			return
	state = SCROLL_V
	_held.clear()


func _track(pos: Vector2) -> void:
	var now := Time.get_ticks_msec()
	var delta := pos - _last
	if _target and is_instance_valid(_target):
		if state == SCROLL_H:
			_target.scroll_horizontal -= int(delta.x)
		elif state == SCROLL_V:
			_target.scroll_vertical -= int(delta.y)
	var dt := maxf(1.0, float(now - _last_ms)) / 1000.0
	var v := (-delta.x if state == SCROLL_H else -delta.y) / dt
	_velocity = lerpf(_velocity, v, 0.6)
	_last = pos
	_last_ms = now


func _process(delta: float) -> void:
	if _fling_target == null or not is_instance_valid(_fling_target):
		_stop_fling()
		return
	if _fling_horizontal:
		_fling_target.scroll_horizontal += int(_velocity * delta)
	else:
		_fling_target.scroll_vertical += int(_velocity * delta)
	_velocity *= pow(fling_friction, delta)
	if absf(_velocity) < 20.0:
		_stop_fling()


func _stop_fling() -> void:
	_velocity = 0.0
	_fling_target = null
	set_process(false)


func _replay() -> void:
	var events := _held.duplicate()
	_held.clear()
	_replaying = true
	for e in events:
		get_viewport().push_input(e, true)   # events here are already in viewport coordinates
	_replaying = false


func _handled() -> void:
	get_viewport().set_input_as_handled()


## The top-most visible ScrollContainer under `pos` that can scroll that way (vertical when
## `vertical`, else horizontal). Later in the tree = drawn on top.
func _scroll_at(pos: Vector2, vertical: bool) -> ScrollContainer:
	var best: ScrollContainer = null
	for s in _scrolls:
		if not is_instance_valid(s) or not s.is_visible_in_tree():
			continue
		var mode := s.vertical_scroll_mode if vertical else s.horizontal_scroll_mode
		if mode == ScrollContainer.SCROLL_MODE_DISABLED:
			continue
		if not s.get_global_rect().has_point(pos):
			continue
		if best == null or s.is_greater_than(best):
			best = s
	# A popup drawn over the scroll area (later in the tree, not inside it) owns the touch.
	if best and _covered(best, pos):
		return null
	return best


func _covered(s: ScrollContainer, pos: Vector2) -> bool:
	for g in modal_groups:
		for n in get_tree().get_nodes_in_group(g):
			if n is Control and n.is_visible_in_tree() and n.get_global_rect().has_point(pos) \
					and n.is_greater_than(s) and not s.is_ancestor_of(n):
				return true
	return false


func _slider_at(pos: Vector2, root: Node) -> Range:
	if root == null:
		return null
	for n in root.find_children("*", "Range", true, false):
		if (n is HSlider or n is HScrollBar) and n.is_visible_in_tree() and n.get_global_rect().grow(8).has_point(pos):
			return n
	return null
