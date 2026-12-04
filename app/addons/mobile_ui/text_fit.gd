class_name TextFit
extends Node
## Keeps long control texts on screen at big text sizes. Add one anywhere in the tree; it fixes
## controls as they are created, also later ones:
## - Tick boxes and switches (CheckBox, CheckButton) wrap their text onto more lines instead
##   of pushing the screen wider (unless they sit in a row next to other controls).
## - Buttons with long text in a column wrap too.
## Labels are left alone: give them autowrap_mode yourself where it makes sense.

## Buttons with at least this many characters wrap when they are in a column.
@export var long_button_chars := 18


func _ready() -> void:
	get_tree().node_added.connect(_on_node_added)
	for n in get_tree().root.find_children("*", "BaseButton", true, false):
		_fix.call_deferred(n)


func _on_node_added(n: Node) -> void:
	if n is Button:
		_fix.call_deferred(n)   # wait until text and parent are set


func _fix(n: Node) -> void:
	if not is_instance_valid(n) or not n is Button:
		return
	var b := n as Button
	if b.autowrap_mode != TextServer.AUTOWRAP_OFF or b.get_parent() == null:
		return
	var in_row := b.get_parent() is HBoxContainer or b.get_parent() is HFlowContainer or b.get_parent() is GridContainer
	if in_row:
		return
	if b is CheckBox or b is CheckButton or b.text.length() >= long_button_chars:
		b.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
