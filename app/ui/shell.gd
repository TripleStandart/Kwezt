extends Control
## The app's frame: title, Favor line, quick-add row, tab buttons and the scrolling area every
## screen is drawn into. Layout lives in shell.tscn (edit it in the Godot editor); main.gd fills
## it. Tab buttons must stay in the same order as main.gd's TABS.

signal tab_pressed(index: int)

## On a wide computer window the column stays readable: wider windows get side margins.
@export var max_column_width := 760.0


func _ready() -> void:
	var bar := %TabBar
	for i in bar.get_child_count():
		(bar.get_child(i) as Button).pressed.connect(func(): tab_pressed.emit(i))
	resized.connect(_fit_column)
	_fit_column()


func _fit_column() -> void:
	var side := maxf(0.0, (size.x - max_column_width) / 2.0)
	$Outer.offset_left = side
	$Outer.offset_right = -side


func tab_buttons() -> Array[Node]:
	return %TabBar.get_children()
