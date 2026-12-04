@tool
extends VBoxContainer
## A big number with a small caption under it ("12 / done"). Layout in stat.tscn.

@export var value_text := "12":
	set(v):
		value_text = v
		if is_node_ready():
			%Value.text = v
@export var caption_text := "done":
	set(v):
		caption_text = v
		if is_node_ready():
			%Caption.text = v


func _ready() -> void:
	%Value.text = value_text
	%Caption.text = caption_text


## Sets both texts; a colour with alpha 0 keeps the theme's text colour.
func show_value(value: String, caption: String, color := Color(0, 0, 0, 0)) -> void:
	value_text = value
	caption_text = caption
	%Value.text = value
	%Caption.text = caption
	if color.a > 0:
		%Value.add_theme_color_override("font_color", color)
