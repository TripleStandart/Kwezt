extends VBoxContainer
## A number box you can type in, drag up or down, scroll with the mouse wheel, or step with the
## ▲ ▼ buttons (hold to repeat). Made for hours and minutes, but general: set min_value,
## max_value, wrap and digits. Has no Kwezt code in it, so it can be copied into any Godot 4
## project. Looks follow the theme (Button, LineEdit).
##
## Dragging speeds up the further you drag, so 0..59 is quick to cross but a small drag still
## moves by one. With wrap on, going past the end starts again at the other end and emits
## `wrapped(+1 or -1)`, so an hour box can follow its minute box (59 -> 00 moves the hour on).
##
##   var m := NumberDial.new(); m.max_value = 59; m.wrap = true; m.value = 30
##   m.value_changed.connect(func(v): print(v))

signal value_changed(value: int)
## +1 when the value went past max_value to min_value, -1 the other way (wrap only).
signal wrapped(direction: int)
## The person typed a full number (as many digits as `digits`): good moment to jump on.
signal filled

@export var min_value := 0
@export var max_value := 59
@export var wrap := true
@export var digits := 2
## Pixels of drag per step at the start (smaller = faster).
@export var drag_pixels := 14.0
@export var font_size := 34

var value := 0:
	set(v):
		value = clampi(v, min_value, max_value)
		if field:
			field.text = _text(value)

var field: LineEdit
var _up: Button
var _down: Button
var _press_y := 0.0
var _moved := 0       # steps applied during the current drag
var _pressed := false
var _dragging := false
var _repeat: Timer
var _repeat_dir := 0
var _repeat_count := 0


func _init() -> void:
	add_theme_constant_override("separation", 4)
	alignment = BoxContainer.ALIGNMENT_CENTER


func _ready() -> void:
	_up = _step_button("▲", 1)
	add_child(_up)
	field = LineEdit.new()
	field.text = _text(value)
	field.alignment = HORIZONTAL_ALIGNMENT_CENTER
	field.max_length = digits
	field.virtual_keyboard_type = LineEdit.KEYBOARD_TYPE_NUMBER
	field.select_all_on_focus = true
	field.context_menu_enabled = false
	field.custom_minimum_size = Vector2(28 + font_size * digits * 0.75, font_size + 26)
	field.add_theme_font_size_override("font_size", font_size)
	field.tooltip_text = "Type a number, drag up or down, or use the arrows."
	field.mouse_default_cursor_shape = Control.CURSOR_VSIZE
	field.gui_input.connect(_on_field_input)
	field.text_changed.connect(_on_text_changed)
	field.text_submitted.connect(func(_t): _commit_text(); field.release_focus())
	field.focus_exited.connect(_commit_text)
	add_child(field)
	_down = _step_button("▼", -1)
	add_child(_down)
	_repeat = Timer.new()
	_repeat.one_shot = false
	_repeat.timeout.connect(_on_repeat)
	add_child(_repeat)


func _text(v: int) -> String:
	return str(v).pad_zeros(digits)


## Moves by `n` steps, wrapping around if allowed. Emits value_changed (and wrapped).
func step(n: int) -> void:
	var span := max_value - min_value + 1
	var raw := value + n
	var carry := 0
	if wrap:
		while raw > max_value:
			raw -= span
			carry += 1
		while raw < min_value:
			raw += span
			carry -= 1
	value = raw
	if carry != 0:
		wrapped.emit(signi(carry))
	value_changed.emit(value)


func _step_button(text: String, dir: int) -> Button:
	var b := Button.new()
	b.text = text
	b.focus_mode = Control.FOCUS_NONE
	b.custom_minimum_size = Vector2(0, 36)
	b.add_theme_font_size_override("font_size", 14)
	b.tooltip_text = "One up (hold to keep going)." if dir > 0 else "One down (hold to keep going)."
	b.button_down.connect(func():
		step(dir)
		_repeat_dir = dir
		_repeat_count = 0
		_repeat.start(0.4))
	b.button_up.connect(func(): _repeat.stop())
	return b


func _on_repeat() -> void:
	# Holding a button: after a short pause, repeat, then faster.
	_repeat_count += 1
	_repeat.wait_time = 0.12 if _repeat_count < 8 else 0.05
	step(_repeat_dir)


func _on_field_input(ev: InputEvent) -> void:
	if ev is InputEventMouseButton:
		var mb := ev as InputEventMouseButton
		if mb.button_index == MOUSE_BUTTON_WHEEL_UP and mb.pressed:
			step(1)
			field.accept_event()
		elif mb.button_index == MOUSE_BUTTON_WHEEL_DOWN and mb.pressed:
			step(-1)
			field.accept_event()
		elif mb.button_index == MOUSE_BUTTON_LEFT:
			if field.has_focus() and not _pressed and mb.pressed:
				return # already typing: let the box place the caret
			field.accept_event()
			if mb.pressed:
				_pressed = true
				_dragging = false
				_press_y = mb.position.y
				_moved = 0
			else:
				var was_drag := _dragging
				_pressed = false
				_dragging = false
				if not was_drag:
					# A tap: start typing.
					field.grab_focus()
					field.select_all()
					if field.has_method("edit"):
						field.call("edit")
	elif ev is InputEventMouseMotion and _pressed:
		var dy := _press_y - (ev as InputEventMouseMotion).position.y
		if not _dragging and absf(dy) < 6.0:
			return
		_dragging = true
		field.accept_event()
		# Faster the further you go: 1 step per drag_pixels at first, then more. Step from
		# where we are, so passing the end wraps (and carries) correctly.
		var steps := int(signf(dy) * pow(absf(dy) / drag_pixels, 1.3))
		if steps != _moved:
			step(steps - _moved)
			_moved = steps


func _on_text_changed(t: String) -> void:
	var clean := ""
	for ch in t:
		if ch >= "0" and ch <= "9":
			clean += ch
	if clean != t:
		var caret := field.caret_column
		field.text = clean
		field.caret_column = mini(caret, clean.length())
	if clean.length() >= digits:
		_commit_text()
		filled.emit()


func _commit_text() -> void:
	if field.text.is_empty():
		field.text = _text(value)
		return
	var v := clampi(int(field.text), min_value, max_value)
	var changed := v != value
	value = v
	if changed:
		value_changed.emit(value)
